use super::{
    AppState, log_error,
    model::{CountdownAppearance, CountdownSkin, Settings, Snapshot},
    native_reminder, platform, position,
    reminder_lifetime::{CardKind, ReminderLifetime},
    widget,
};
use std::{sync::Mutex, time::Instant};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

const COUNTDOWN_WIDTH: f64 = 102.;
const COUNTDOWN_HEIGHT: f64 = 27.;
const SPEECH_COUNTDOWN_HEIGHT: f64 = 102.;
const SETTINGS_GRACE: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Default)]
pub(super) struct SettingsState {
    hidden_at: Option<Instant>,
    draft: Option<serde_json::Value>,
    placement: Option<position::Placement>,
}

fn set_visible(window: &tauri::WebviewWindow, visible: bool) -> tauri::Result<()> {
    if visible {
        window.show()?;
    } else {
        window.hide()?;
    }
    // Hiding the HWND alone leaves document.visibilityState at "visible".

    #[cfg(windows)]
    let _ = window.with_webview(move |view| {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
        };
        use windows_core::Interface;
        // SAFETY: with_webview supplies the live controller on its owning UI thread.
        unsafe {
            let controller = view.controller();
            let _ = controller.SetIsVisible(visible);
            // Older runtimes may not support the memory hint.
            if let Ok(core) = controller
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_19>())
            {
                let level = if visible {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                };
                let _ = core.SetMemoryUsageTargetLevel(level);
            }
        }
    });
    Ok(())
}

pub(super) fn countdown_size(appearance: CountdownAppearance) -> tauri::LogicalSize<f64> {
    let height = match appearance.skin {
        CountdownSkin::Classic => COUNTDOWN_HEIGHT,
        _ if appearance.speech => SPEECH_COUNTDOWN_HEIGHT,
        CountdownSkin::Chick => 82.,
        _ if appearance.holiday_outfit => 78.,
        _ => 64.,
    };
    tauri::LogicalSize::new(COUNTDOWN_WIDTH, height)
}

pub(super) fn restore_countdown(app: &tauri::AppHandle, retry: bool) {
    let state = app.state::<AppState>();
    let Ok(runtime) = state.lock() else { return };
    let (visible, look, pos) = (
        runtime.countdown_visible,
        runtime.countdown_appearance,
        runtime.countdown_position.clone(),
    );
    drop(runtime);
    if visible
        && !widget::active()
        && app.get_webview_window("countdown").is_none()
        && let Err(e) = create_countdown(app, look, pos, false)
    {
        log_error(app, format!("悬浮窗启动失败，提醒仍在运行：{e}"));
        if retry {
            let handle = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(10));
                let app = handle.clone();
                let _ = handle.run_on_main_thread(move || restore_countdown(&app, false));
            });
        }
    }
}

pub(super) fn create_countdown(
    app: &tauri::AppHandle,
    appearance: CountdownAppearance,
    placement: Option<position::Placement>,
    challenge: bool,
) -> Result<(), String> {
    if !challenge {
        match widget::show(app, appearance, placement.as_ref()) {
            Ok(()) => return Ok(()),
            Err(e) => log_error(app, format!("原生悬浮窗不可用，切换兼容显示：{e}")),
        }
    }
    create_web_countdown(app, appearance, placement, challenge).map_err(|e| e.to_string())?;
    widget::hide();
    Ok(())
}

pub(super) fn fallback_countdown(app: &tauri::AppHandle) -> Result<tauri::WebviewWindow, String> {
    let state = app.state::<AppState>();
    let runtime = state.lock().map_err(|e| e.to_string())?;
    let visible = runtime.countdown_visible;
    let appearance = runtime.countdown_appearance;
    let placement = runtime.countdown_position.clone();
    drop(runtime);
    if !visible || app.get_webview_window("countdown").is_some() {
        return Err("悬浮窗状态已改变".into());
    }
    create_web_countdown(app, appearance, placement, false).map_err(|e| e.to_string())
}

fn create_web_countdown(
    app: &tauri::AppHandle,
    appearance: CountdownAppearance,
    placement: Option<position::Placement>,
    challenge: bool,
) -> tauri::Result<tauri::WebviewWindow> {
    let size = countdown_size(appearance);
    let url = if challenge {
        "index.html?view=countdown&challenge=1"
    } else {
        "index.html?view=countdown"
    };
    let countdown = WebviewWindowBuilder::new(app, "countdown", WebviewUrl::App(url.into()))
        .title("下班与加班计时")
        .inner_size(size.width, size.height)
        .min_inner_size(COUNTDOWN_WIDTH, COUNTDOWN_HEIGHT)
        .shadow(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .build()?;
    // Windows can clamp very small windows during creation. Resize once the HWND exists.
    let result = countdown
        .set_size(size)
        .and_then(|_| position::restore(&countdown, placement.as_ref(), size))
        .and_then(|_| set_visible(&countdown, true));
    if result.is_err() {
        let _ = countdown.destroy();
    }
    result.map(|_| countdown)
}

fn open_settings(app: &tauri::AppHandle) -> tauri::Result<()> {
    let window = match app.get_webview_window("main") {
        Some(window) => window,
        None => {
            let window =
                WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?.build()?;
            let placement = app
                .state::<Mutex<SettingsState>>()
                .lock()
                .ok()
                .and_then(|state| state.placement.clone());
            if let Some(saved) = placement {
                let size = window.outer_size()?.to_logical(window.scale_factor()?);
                let _ = position::restore(&window, Some(&saved), size);
            }
            window
        }
    };
    set_visible(&window, true)?;
    if let Ok(mut state) = app.state::<Mutex<SettingsState>>().lock() {
        state.hidden_at = None;
    }
    window.unminimize()?;
    window.set_focus()
}

pub(super) fn show_settings(app: &tauri::AppHandle) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || {
        if handle.get_webview_window("main").is_none()
            && !std::env::args().any(|arg| arg == "--web-settings")
        {
            match crate::dashboard::show(&handle) {
                Ok(()) => return,
                Err(e) => log_error(&handle, format!("原生设置不可用，使用兼容界面：{e}")),
            }
        }
        show_web_settings(&handle);
    }) {
        log_error(app, e.to_string());
    }
}
pub(crate) fn show_web_settings(app: &tauri::AppHandle) {
    if let Err(error) = open_settings(app) {
        log_error(app, format!("打开设置失败：{error}"));
    }
}

pub(super) fn close_settings(window: &tauri::WebviewWindow) {
    let placement = position::capture(window).ok().flatten();
    if let Err(error) = set_visible(window, false) {
        log_error(window.app_handle(), error.to_string());
    } else if let Ok(mut state) = window.state::<Mutex<SettingsState>>().lock() {
        state.hidden_at = Some(Instant::now());
        state.placement = placement;
    }
}

pub(super) fn reminder_monitor(app: &tauri::AppHandle) -> tauri::Result<Option<tauri::Monitor>> {
    if let Some(window) = app.get_webview_window("main")
        && let Ok(Some(monitor)) = window.current_monitor()
    {
        return Ok(Some(monitor));
    }
    let placement = app
        .state::<Mutex<SettingsState>>()
        .lock()
        .ok()
        .and_then(|state| state.placement.clone());
    if let Some(placement) = placement
        && let Ok(monitors) = app.available_monitors()
        && let Some(monitor) = placement.monitor_on(&monitors)
    {
        return Ok(Some(monitor.clone()));
    }
    app.primary_monitor()
}

pub(super) fn release_idle_settings(app: &tauri::AppHandle) {
    let state = app.state::<Mutex<SettingsState>>();
    let Ok(mut state) = state.lock() else { return };
    if !state
        .hidden_at
        .is_some_and(|since| since.elapsed() >= SETTINGS_GRACE)
    {
        return;
    }
    state.hidden_at = None;
    drop(state);
    if let Some(window) = app.get_webview_window("main")
        && matches!(window.is_visible(), Ok(false))
        && let Err(error) = window.destroy()
    {
        log_error(app, format!("释放设置窗口失败：{error}"));
    }
}

// Unsaved form fields may be incomplete. Never deserialize them as live settings.
#[tauri::command]
pub(super) fn get_settings_draft(
    window: tauri::WebviewWindow,
    state: State<'_, Mutex<SettingsState>>,
) -> Result<Option<serde_json::Value>, String> {
    if window.label() != "main" {
        return Err("仅设置窗口可访问草稿".into());
    }
    Ok(state.lock().map_err(|e| e.to_string())?.draft.clone())
}

#[tauri::command]
pub(super) fn set_settings_draft(
    window: tauri::WebviewWindow,
    state: State<'_, Mutex<SettingsState>>,
    draft: Option<serde_json::Value>,
) -> Result<(), String> {
    if window.label() != "main" {
        return Err("仅设置窗口可访问草稿".into());
    }
    state.lock().map_err(|e| e.to_string())?.draft = draft;
    Ok(())
}

pub(super) fn hide_reminder(app: &tauri::AppHandle) {
    hide_reminder_if(app, |_| true);
}

pub(super) fn hide_reminder_if(
    app: &tauri::AppHandle,
    should_hide: impl FnOnce(&ReminderLifetime) -> bool,
) {
    if let Ok(mut lifetime) = app.state::<Mutex<ReminderLifetime>>().lock() {
        if !should_hide(&lifetime) {
            return;
        }
        lifetime.clear();
    }
    native_reminder::hide();
}

pub(super) fn change_countdown_visibility(
    app: &tauri::AppHandle,
    visible: Option<bool>,
) -> Result<(), String> {
    set_visibility(app, visible, false)
}

fn set_visibility(
    app: &tauri::AppHandle,
    visible: Option<bool>,
    challenge: bool,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut runtime = state.lock().map_err(|e| e.to_string())?;
    let previous = runtime.countdown_visible;
    let visible = visible.unwrap_or(!previous);
    let appearance = runtime.countdown_appearance;
    if challenge && appearance.skin != CountdownSkin::Chick {
        return Err("请先选择鸡哥皮肤".into());
    }
    if visible == previous {
        if challenge && visible {
            let placement = runtime.countdown_position.clone();
            drop(runtime);
            if app.get_webview_window("countdown").is_some() {
                return app
                    .emit_to("countdown", "start-chick-challenge", ())
                    .map_err(|e| e.to_string());
            }
            return create_countdown(app, appearance, placement, true);
        }
        return Ok(());
    }
    let placement = runtime.countdown_position.clone();
    runtime.countdown_visible = visible;
    if let Err(error) = runtime.persist() {
        runtime.countdown_visible = previous;
        return Err(error);
    }
    drop(runtime);
    // WebView creation pumps the window loop. Never hold Runtime across it.
    let result = if visible {
        create_countdown(app, appearance, placement, challenge)
    } else {
        widget::hide();
        app.get_webview_window("countdown")
            .map_or(Ok(()), |window| window.destroy().map_err(|e| e.to_string()))
    };
    if let Err(error) = result {
        let mut runtime = state.lock().map_err(|e| e.to_string())?;
        runtime.countdown_visible = previous;
        runtime.persist()?;
        return Err(error.to_string());
    }
    app.emit("state-changed", ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub(super) async fn set_countdown_visibility(
    app: tauri::AppHandle,
    visible: bool,
    challenge: Option<bool>,
) -> Result<(), String> {
    on_ui(app, move |app| {
        set_visibility(&app, Some(visible), challenge.unwrap_or(false))
    })
    .await
}

#[tauri::command]
pub(super) async fn end_challenge(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if window.label() != "countdown" {
        return Err("无效的球场窗口".into());
    }
    on_ui(app, move |app| {
        let state = app.state::<AppState>();
        let runtime = state.lock().map_err(|e| e.to_string())?;
        if !runtime.countdown_visible {
            return Ok(());
        }
        let appearance = runtime.countdown_appearance;
        let placement = runtime.countdown_position.clone();
        drop(runtime);
        widget::show(&app, appearance, placement.as_ref())?;
        if let Err(error) = window.destroy() {
            widget::hide();
            return Err(error.to_string());
        }
        Ok(())
    })
    .await
}

// WebView creation cannot run in synchronous IPC. Native HWND and Direct2D
// resources, on the other hand, must always be accessed on the UI thread.
async fn on_ui<T: Send + 'static>(
    app: tauri::AppHandle,
    op: impl FnOnce(tauri::AppHandle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.try_send(op(handle));
    })
    .map_err(|e| e.to_string())?;
    rx.recv().await.ok_or("窗口线程已退出")?
}

#[tauri::command]
pub(super) async fn set_countdown_appearance(
    app: tauri::AppHandle,
    appearance: CountdownAppearance,
) -> Result<Snapshot, String> {
    on_ui(app, move |app| apply_appearance(app, appearance)).await
}

pub(crate) fn apply_appearance(
    app: tauri::AppHandle,
    appearance: CountdownAppearance,
) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut runtime = state.lock().map_err(|e| e.to_string())?;
    let previous = runtime.countdown_appearance;
    if previous == appearance {
        return Ok(runtime.snapshot());
    }
    let window = app.get_webview_window("countdown");
    let placement = window
        .as_ref()
        .map(position::capture)
        .transpose()
        .map_err(|e| e.to_string())?
        .flatten()
        .or_else(|| runtime.countdown_position.clone());
    let resize = |options| {
        let Some(window) = &window else {
            return Ok(());
        };
        let size = countdown_size(options);
        window.set_size(size)?;
        position::restore(window, placement.as_ref(), size)
    };
    let size_changed = countdown_size(appearance) != countdown_size(previous);
    if size_changed && let Err(error) = resize(appearance) {
        let _ = resize(previous);
        return Err(error.to_string());
    }
    runtime.countdown_appearance = appearance;
    if let Err(error) = runtime.persist() {
        runtime.countdown_appearance = previous;
        if size_changed {
            let _ = resize(previous);
        }
        return Err(error);
    }
    let snapshot = runtime.snapshot();
    let refresh_native = runtime.countdown_visible && window.is_none();
    drop(runtime);
    if refresh_native && let Err(error) = widget::show(&app, appearance, placement.as_ref()) {
        let mut runtime = state.lock().map_err(|e| e.to_string())?;
        runtime.countdown_appearance = previous;
        runtime.persist()?;
        return Err(error);
    }
    app.emit("state-changed", ()).map_err(|e| e.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(super) fn countdown_peek_side(
    window: tauri::WebviewWindow,
) -> Result<Option<&'static str>, String> {
    position::capture(&window)
        .map(|placement| placement.and_then(|p| p.peek_side()))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(super) fn move_countdown(
    window: tauri::WebviewWindow,
    x: f64,
    y: f64,
    finished: Option<bool>,
) -> Result<(), String> {
    if window.label() != "countdown"
        || !(0. ..=COUNTDOWN_WIDTH).contains(&x)
        || !(0. ..=SPEECH_COUNTDOWN_HEIGHT).contains(&y)
    {
        return Err("无效的倒计时窗口拖动位置".into());
    }
    let cursor = window.cursor_position().map_err(|e| e.to_string())?;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    window
        .set_position(tauri::PhysicalPosition::new(
            (cursor.x - x * scale).round() as i32,
            (cursor.y - y * scale).round() as i32,
        ))
        .map_err(|e| e.to_string())?;
    if finished == Some(true) {
        let placement = position::capture(&window).map_err(|e| e.to_string())?;
        if let Some(mut placement) = placement {
            let state = window.state::<AppState>();
            let mut runtime = state.lock().map_err(|e| e.to_string())?;
            if runtime.countdown_appearance.edge_peek
                && runtime.countdown_appearance.skin != CountdownSkin::Classic
            {
                placement.snap_if_near(&window).map_err(|e| e.to_string())?;
            }
            runtime.countdown_position = Some(placement);
            runtime.persist()?;
        }
    }
    Ok(())
}

pub(super) fn show_reminder(
    app: &tauri::AppHandle,
    settings: &Settings,
    kind: CardKind,
) -> Result<(), String> {
    let state = app.state::<Mutex<ReminderLifetime>>();
    let mut lifetime = state.lock().map_err(|e| e.to_string())?;
    if kind == CardKind::Preview
        && lifetime
            .card()
            .is_some_and(|card| card.kind != CardKind::Preview)
    {
        return Err("正式提醒正在显示，请稍后再预览".into());
    }
    let deadline = lifetime.show(Instant::now(), settings, kind);
    if let Err(error) = native_reminder::show(
        app,
        lifetime.card().expect("just activated"),
        settings,
        deadline,
    ) {
        lifetime.clear();
        return Err(error);
    }
    drop(lifetime);
    let _ = app.emit("reminder-shown", ());
    schedule_reminder_hide(app, deadline);
    if settings.sound {
        platform::play_sound();
    }
    Ok(())
}

fn schedule_reminder_hide(app: &tauri::AppHandle, deadline: Instant) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        let handler = app.clone();
        let _ = app.run_on_main_thread(move || {
            hide_reminder_if(&handler, |lifetime| {
                lifetime.should_hide(deadline, Instant::now())
            });
        });
    });
}

pub(crate) fn remember_native(app: &tauri::AppHandle, x: i32, y: i32, w: i32, h: i32) {
    if let Ok(Some(m)) = app.monitor_from_point(f64::from(x + w / 2), f64::from(y + h / 2)) {
        let size = tauri::PhysicalSize::new(w as u32, h as u32).to_logical(m.scale_factor());
        if let Ok(mut s) = app.state::<Mutex<SettingsState>>().lock() {
            s.placement = Some(position::capture_at(
                &m,
                tauri::PhysicalPosition::new(x, y),
                size,
            ));
        }
    }
}
pub(crate) fn native_position(
    app: &tauri::AppHandle,
    w: i32,
    h: i32,
    dpi: u32,
) -> Option<(i32, i32)> {
    let pos = app
        .state::<Mutex<SettingsState>>()
        .lock()
        .ok()?
        .placement
        .clone()?;
    let screens = app.available_monitors().ok()?;
    let monitor = pos.monitor_on(&screens)?;
    let size = tauri::PhysicalSize::new(w as u32, h as u32).to_logical(f64::from(dpi) / 96.);
    let p = position::coordinates(monitor, Some(&pos), size);
    Some((p.x, p.y))
}
