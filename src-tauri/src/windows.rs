use super::{
    AppState,
    model::{CountdownAppearance, CountdownSkin, Settings, Snapshot},
    platform, position,
    reminder_lifetime::{CardKind, ReminderLifetime},
};
use std::{sync::Mutex, time::Instant};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

const COUNTDOWN_WIDTH: f64 = 102.;
const COUNTDOWN_HEIGHT: f64 = 27.;
const SPEECH_COUNTDOWN_HEIGHT: f64 = 102.;
const REMINDER_WIDTH: f64 = 320.;
const REMINDER_HEIGHT: f64 = 164.;

fn countdown_size(appearance: CountdownAppearance) -> tauri::LogicalSize<f64> {
    let height = match appearance.skin {
        CountdownSkin::Classic => COUNTDOWN_HEIGHT,
        _ if appearance.speech => SPEECH_COUNTDOWN_HEIGHT,
        CountdownSkin::Chick => 82.,
        _ if appearance.holiday_outfit => 78.,
        _ => 64.,
    };
    tauri::LogicalSize::new(COUNTDOWN_WIDTH, height)
}

pub(super) fn create_windows(
    app: &tauri::App,
    appearance: CountdownAppearance,
    placement: Option<position::Placement>,
    countdown_visible: bool,
) -> tauri::Result<()> {
    let size = countdown_size(appearance);
    // Prepare the hidden card during setup so synchronous commands never
    // create WebViews while the UI thread is servicing IPC.
    WebviewWindowBuilder::new(
        app,
        "reminder",
        WebviewUrl::App("index.html?view=reminder".into()),
    )
    .title("下班啦 · 提醒")
    .inner_size(REMINDER_WIDTH, REMINDER_HEIGHT)
    .resizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focused(false)
    .visible(false)
    .build()?;

    let countdown = WebviewWindowBuilder::new(
        app,
        "countdown",
        WebviewUrl::App("index.html?view=countdown".into()),
    )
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
    countdown.set_size(size)?;
    position::restore(&countdown, placement.as_ref(), size)?;
    if countdown_visible {
        countdown.show()?;
    }
    Ok(())
}

pub(super) fn show_settings(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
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
    if let Some(window) = app.get_webview_window("reminder") {
        let _ = window.hide();
    }
}

pub(super) fn change_countdown_visibility(
    app: &tauri::AppHandle,
    visible: Option<bool>,
) -> Result<(), String> {
    let window = app
        .get_webview_window("countdown")
        .ok_or_else(|| "无法找到倒计时悬浮窗".to_string())?;
    let state = app.state::<AppState>();
    let mut runtime = state.lock().map_err(|e| e.to_string())?;
    let previous = runtime.countdown_visible;
    let visible = visible.unwrap_or(!previous);
    if visible != previous {
        runtime.countdown_visible = visible;
        if let Err(error) = runtime.persist() {
            runtime.countdown_visible = previous;
            return Err(error);
        }
    }
    drop(runtime);
    let shown = if visible {
        window.show()
    } else {
        window.hide()
    };
    app.emit("state-changed", ()).map_err(|e| e.to_string())?;
    shown.map_err(|e| e.to_string())
}

#[tauri::command]
pub(super) fn set_countdown_visibility(app: tauri::AppHandle, visible: bool) -> Result<(), String> {
    change_countdown_visibility(&app, Some(visible))
}

#[tauri::command]
pub(super) fn set_countdown_appearance(
    app: tauri::AppHandle,
    appearance: CountdownAppearance,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut runtime = state.lock().map_err(|e| e.to_string())?;
    let previous = runtime.countdown_appearance;
    let window = app
        .get_webview_window("countdown")
        .ok_or("无法找到倒计时悬浮窗")?;
    let placement = position::capture(&window)
        .map_err(|e| e.to_string())?
        .or_else(|| runtime.countdown_position.clone());
    let resize = |options| {
        let size = countdown_size(options);
        window.set_size(size)?;
        position::restore(&window, placement.as_ref(), size)
    };
    let size_changed = countdown_size(appearance) != countdown_size(previous);
    if size_changed {
        if let Err(error) = resize(appearance) {
            let _ = resize(previous);
            return Err(error.to_string());
        }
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
    drop(runtime);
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
    if lifetime
        .card()
        .is_some_and(|card| matches!(card.kind, CardKind::Offwork { .. }))
    {
        return Err("正式提醒正在显示，请稍后再预览".into());
    }
    let window = app
        .get_webview_window("reminder")
        .ok_or("无法找到提醒窗口")?;
    let monitor = app
        .get_webview_window("main")
        .and_then(|w| w.current_monitor().ok().flatten())
        .or(window.primary_monitor().map_err(|e| e.to_string())?);
    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let size = &area.size;
        let pos = &area.position;
        window
            .set_position(tauri::PhysicalPosition::new(
                pos.x + (f64::from(size.width) - (REMINDER_WIDTH + 20.) * scale).max(0.) as i32,
                pos.y + (f64::from(size.height) - (REMINDER_HEIGHT + 20.) * scale).max(0.) as i32,
            ))
            .map_err(|e| e.to_string())?;
    }
    window.show().map_err(|e| e.to_string())?;
    let deadline = lifetime.show(Instant::now(), settings, kind);
    if let Err(error) = app.emit("reminder-shown", lifetime.card()) {
        lifetime.clear();
        let _ = window.hide();
        return Err(error.to_string());
    }
    drop(lifetime);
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
