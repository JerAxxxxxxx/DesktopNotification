//! One native HWND on Tauri's UI thread. No secondary message loop or worker process.
use super::{
    break_badge, caption, line, outfit, remaining,
    render::{Action, Frame, Surface},
};
use crate::{
    AppState, log_error,
    model::{CountdownAppearance, CountdownSkin as Skin, clock},
    platform,
    position::{self, Placement},
    windows,
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use tauri::{Manager, PhysicalPosition};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Controls::{
                TOOLTIPS_CLASSW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_UPDATETIPTEXTW,
                TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW, WM_MOUSELEAVE,
            },
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const CLOCK: usize = 1;
const CLICK: usize = 2;
const REDRAW: u32 = WM_APP + 11;
const OPEN: u32 = WM_APP + 12;
const DRAG_LIMIT: f64 = 4.;
const FALLBACK_AFTER: u8 = 3;

struct Widget {
    hwnd: HWND,
    tooltip: HWND,
    tip_text: Vec<u16>,
    app: tauri::AppHandle,
    surface: Surface,
    failed_frames: u8,
    look: CountdownAppearance,
    hover: bool,
    grip: Option<(i32, i32)>,
    dragged: bool,
    edge: Option<&'static str>,
    click: Option<(Instant, i32, i32)>,
    motion: bool,
    next_move: usize,
    next_idle: Instant,
    animation: Option<(Action, Instant)>,
    previous: Option<(i32, i32, i64)>,
    celebrated: Option<i32>,
    seconds: Option<i32>,
    badge: Option<&'static str>,
    hat: Option<usize>,
    speech: Option<(Instant, String)>,
    line_index: usize,
    game: Option<crate::court::Game>,
}
thread_local! {static ACTIVE:RefCell<Option<Widget>>=const {RefCell::new(None)};}

impl Drop for Widget {
    fn drop(&mut self) {
        // SAFETY: the owner is removed from ACTIVE before destroying its window.
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
fn next_idle() -> Instant {
    let jitter = chrono::Local::now().timestamp_subsec_nanos() % 421;
    Instant::now() + Duration::from_secs(300 + u64::from(jitter))
}

pub(crate) fn active() -> bool {
    ACTIVE.with(|slot| slot.try_borrow().map_or(true, |w| w.is_some()))
}

pub(crate) fn hide() {
    let old = ACTIVE.with(|slot| slot.take());
    drop(old);
}

pub(crate) fn motion_enabled() -> bool {
    let mut enabled = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled != 0
}

pub(crate) fn show(
    app: &tauri::AppHandle,
    look: CountdownAppearance,
    saved: Option<&Placement>,
) -> Result<(), String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let primary = app.primary_monitor().map_err(|e| e.to_string())?;
    let m = saved
        .and_then(|p| p.monitor_on(&monitors))
        .or(primary.as_ref())
        .or(monitors.first())
        .ok_or("无法定位屏幕")?;
    let size = windows::countdown_size(look);
    let pos = position::coordinates(m, saved, size);
    // Reuse the same HWND and interaction state for edits to this pet.
    let updated = ACTIVE.with(|slot| -> Result<bool, String> {
        let mut state = slot.try_borrow_mut().map_err(|e| e.to_string())?;
        let Some(w) = state.as_mut().filter(|w| w.look.skin == look.skin) else {
            return Ok(false);
        };
        if w.surface.logical_height != size.height as u32 {
            let surface =
                Surface::sized(size.height as u32, w.surface.dpi).map_err(|e| e.to_string())?;
            // SAFETY: keep the same edge anchor and z-order on the owning UI thread.
            if unsafe {
                SetWindowPos(
                    w.hwnd,
                    null_mut(),
                    pos.x,
                    pos.y,
                    surface.width,
                    surface.height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            } == 0
            {
                return Err(std::io::Error::last_os_error().to_string());
            }
            w.surface = surface;
        }
        w.look = look;
        if !look.motion {
            w.animation = None;
            w.click = None;
        }
        if !look.speech {
            w.speech = None;
        }
        w.previous = None;
        // SAFETY: release the widget borrow before the next draw.
        unsafe {
            PostMessageW(w.hwnd, REDRAW, 0, 0);
        }
        Ok(true)
    })?;
    if updated {
        return Ok(());
    }
    let surface = Surface::sized(size.height as u32, (96. * m.scale_factor()).round() as u32)
        .map_err(|e| e.to_string())?;
    // SAFETY: calls occur on the window thread, handles are owned by Widget.
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("下班与加班计时"),
            WS_POPUP,
            pos.x,
            pos.y,
            surface.width,
            surface.height,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut widget = Widget {
            hwnd,
            tooltip: CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                TOOLTIPS_CLASSW,
                null(),
                WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
                0,
                0,
                0,
                0,
                hwnd,
                null_mut(),
                null_mut(),
                null(),
            ),
            tip_text: Vec::new(),
            app: app.clone(),
            surface,
            failed_frames: 0,
            look,
            hover: false,
            grip: None,
            dragged: false,
            edge: saved.and_then(Placement::peek_side),
            click: None,
            motion: motion_enabled(),
            next_move: 0,
            next_idle: next_idle(),
            animation: None,
            previous: None,
            celebrated: None,
            seconds: None,
            badge: None,
            hat: None,
            speech: None,
            line_index: 0,
            game: None,
        };
        if SetWindowSubclass(hwnd, Some(procedure), 1, 0) == 0 {
            return Err("无法绑定悬浮窗交互".into());
        }
        widget.draw()?;
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if IsWindowVisible(hwnd) == 0 {
            return Err("无法显示悬浮窗".into());
        }
        let old = ACTIVE.with(|slot| slot.replace(Some(widget)));
        drop(old);
    }
    Ok(())
}

pub(crate) fn check_display() {
    ACTIVE.with(|slot| {
        let Ok(mut state) = slot.try_borrow_mut() else {
            return;
        };
        let Some(widget) = state.as_mut() else { return };
        if widget.grip.is_some() {
            return;
        }
        let Ok(monitors) = widget.app.available_monitors() else {
            return;
        };
        let Ok(Some(primary)) = widget.app.primary_monitor() else {
            return;
        };
        let mut r = RECT::default();
        // SAFETY: use only the currently live HWND. Recover if its display disappeared.
        unsafe {
            if GetWindowRect(widget.hwnd, &mut r) == 0 {
                return;
            }
            let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            if monitors.iter().any(|m| {
                let a = m.work_area();
                (a.position.x..a.position.x + a.size.width as i32).contains(&x)
                    && (a.position.y..a.position.y + a.size.height as i32).contains(&y)
            }) {
                return;
            }
            let p = position::coordinates(&primary, None, windows::countdown_size(widget.look));
            widget.edge = None;
            SetWindowPos(
                widget.hwnd,
                null_mut(),
                p.x,
                p.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
            );
            PostMessageW(widget.hwnd, REDRAW, 0, 0);
        }
    })
}

impl Widget {
    fn update_tip(&mut self, start: u16) {
        if self.tooltip.is_null() {
            return;
        }
        let mut text = caption(start, self.seconds);
        if self.badge.is_some() {
            text.push_str(" · 明天休息");
        }
        if self.motion && self.look.motion && self.look.skin == Skin::Chick {
            let next = ["胯下运球", "背带裤舞", "唱跳 Rap", "指尖转球"][self.next_move];
            text.push_str(&format!(" · 单击播放{next}"));
        }
        text.push_str(" · 双击打开主界面");
        if self.game.is_some() {
            text = "按住蓄力，绿区松手 · 点击右上角退出".into();
        }
        let mut wide: Vec<_> = text.encode_utf16().chain([0]).collect();
        if wide == self.tip_text {
            return;
        }
        let msg = if self.tip_text.is_empty() {
            TTM_ADDTOOLW
        } else {
            TTM_UPDATETIPTEXTW
        };
        let info = TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            hwnd: self.hwnd,
            uId: self.hwnd as usize,
            uFlags: TTF_IDISHWND | TTF_SUBCLASS,
            lpszText: wide.as_mut_ptr(),
            ..Default::default()
        };
        // SAFETY: both HWNDs belong to this thread. The owner destroys the
        // tooltip before the last text buffer is dropped.
        unsafe {
            SendMessageW(self.tooltip, msg, 0, &info as *const _ as LPARAM);
        }
        self.tip_text = wide;
    }

    fn update_clock(&mut self) {
        let now = clock();
        if self
            .previous
            .is_some_and(|(_, _, stamp)| stamp == now.timestamp)
        {
            return;
        }
        let state = self.app.state::<AppState>();
        let Ok(runtime) = state.try_lock() else {
            return;
        };
        let Ok(schedule) = runtime.schedule_at(now) else {
            return;
        };
        let start = i32::from(schedule.start) * 60;
        self.seconds = remaining(&schedule, now);
        if self.look.skin != Skin::Classic {
            self.badge = break_badge(&runtime.settings, now, self.seconds);
        }
        drop(runtime);
        self.update_tip(schedule.start);
        if self.previous.is_none_or(|(day, _, _)| day != now.date) {
            self.hat = if self.look.holiday_outfit {
                chrono::NaiveDate::from_num_days_from_ce_opt(now.date).and_then(outfit)
            } else {
                None
            };
        }
        if self.game.is_some() {
            self.previous = Some((now.date, now.second as i32, now.timestamp));
            return;
        }
        if self.look.skin != Skin::Classic
            && self.look.motion
            && self.motion
            && self.celebrated != Some(now.date)
            && self.seconds.is_some_and(|left| left <= 0)
            && self.previous.is_some_and(|(date, second, stamp)| {
                date == now.date && second < start && (1..=2).contains(&(now.timestamp - stamp))
            })
        {
            self.animation = Some((Action::Celebrate, Instant::now()));
            self.celebrated = Some(now.date);
            self.click = None;
        }
        self.previous = Some((now.date, now.second as i32, now.timestamp));
        if Instant::now() >= self.next_idle {
            self.next_idle = next_idle();
            if self.look.skin != Skin::Classic
                && self.look.motion
                && self.motion
                && self.animation.is_none()
                && self.click.is_none()
                && !self.hover
                && self.grip.is_none()
                && !(self.look.edge_peek && self.edge.is_some())
            {
                self.animation = Some((Action::Idle, Instant::now()));
            }
        }
        if self.look.skin != Skin::Classic
            && self.look.speech
            && self
                .speech
                .as_ref()
                .is_none_or(|(last, _)| last.elapsed() >= Duration::from_secs(1800))
        {
            self.speech = Some((
                Instant::now(),
                line(self.seconds, self.line_index, self.hat, self.badge),
            ));
            self.line_index += 1;
        }
    }

    fn draw(&mut self) -> Result<(), String> {
        self.update_clock();
        // SAFETY: widget methods are called exclusively on the UI thread.
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.clamp(96, 480);
        if dpi != self.surface.dpi {
            self.surface =
                Surface::sized(self.surface.logical_height, dpi).map_err(|e| e.to_string())?;
        }
        let action = self.animation.and_then(|(a, at)| {
            let t = at.elapsed().as_secs_f32() * 1000. / a.duration_ms() as f32;
            (t < 1.).then_some((a, t))
        });
        if action.is_none() {
            self.animation = None;
        }
        let peek = if !self.hover
            && self.grip.is_none()
            && action.is_none()
            && self.look.edge_peek
            && self.look.skin != Skin::Classic
        {
            self.edge
        } else {
            None
        };
        let speech = self
            .speech
            .as_ref()
            .filter(|(t, _)| t.elapsed() < Duration::from_secs(4))
            .map(|(_, s)| s.as_str());
        if let Some(g) = &mut self.game {
            g.tick();
        }
        let frame = Frame {
            game: self.game.as_ref(),
            skin: self.look.skin,
            seconds: self.seconds,
            badge: self.badge,
            hover: self.hover,
            motion: self.look.motion && self.motion,
            pressed: self.grip.is_some() && self.look.motion && self.motion,
            peek,
            hat: self.hat,
            speech,
            action,
        };
        self.surface.paint(&frame).map_err(|e| e.to_string())?;
        present(self.hwnd, &self.surface).map_err(|e| e.to_string())?;
        let delay = if self.game.as_ref().is_some_and(|g| g.busy()) || action.is_some() {
            16
        } else {
            1000 - chrono::Local::now().timestamp_subsec_millis()
        };
        // SAFETY: SetTimer replaces this HWND's previous tick. No background animation loop.
        if unsafe { SetTimer(self.hwnd, CLOCK, delay.max(10), None) } == 0 {
            return Err("悬浮窗计时器不可用".into());
        }
        Ok(())
    }

    fn save_position(&mut self) -> Result<(), String> {
        let mut rect = RECT::default();
        // SAFETY: the drag ended on this HWND.
        if unsafe { GetWindowRect(self.hwnd, &mut rect) } == 0 {
            return Err("无法读取悬浮窗位置".into());
        }
        let m = self
            .app
            .monitor_from_point(
                f64::from(rect.left + rect.right) / 2.,
                f64::from(rect.top + rect.bottom) / 2.,
            )
            .map_err(|e| e.to_string())?
            .ok_or("未找到当前显示器")?;
        let size = windows::countdown_size(self.look);
        let mut p = position::capture_at(&m, PhysicalPosition::new(rect.left, rect.top), size);
        if self.look.skin != Skin::Classic && self.look.edge_peek {
            p.snap()
        }
        self.edge = p.peek_side();
        let at = position::coordinates(&m, Some(&p), size);
        // SAFETY: clamp the whole widget to this screen's work area.
        unsafe {
            SetWindowPos(
                self.hwnd,
                null_mut(),
                at.x,
                at.y,
                0,
                0,
                SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        let state = self.app.state::<AppState>();
        let mut runtime = state.lock().map_err(|e| e.to_string())?;
        runtime.countdown_position = Some(p);
        runtime.persist()
    }
    fn play(&mut self) {
        if self.game.is_some() {
            return;
        }
        if self.motion
            && self.look.motion
            && matches!(self.look.skin, Skin::Cat | Skin::Dog | Skin::Dragon)
            && !matches!(self.animation, Some((Action::Celebrate, _)))
        {
            self.animation = Some((Action::Idle, Instant::now()));
            self.next_idle = next_idle();
        }
        if self.motion
            && self.look.motion
            && self.look.skin == Skin::Chick
            && !matches!(self.animation, Some((Action::Celebrate, _)))
        {
            self.animation = Some((Action::MOVES[self.next_move], Instant::now()));
            self.next_move = (self.next_move + 1) % Action::MOVES.len();
        }
    }
    fn click(&mut self, x: i32, y: i32) {
        let interval = platform::double_click_ms();
        // SAFETY: timers and commands are tied to this HWND, and cancelled by destruction.
        unsafe {
            if let Some((at, px, py)) = self.click.take() {
                KillTimer(self.hwnd, CLICK);
                if at.elapsed().as_millis() <= u128::from(interval)
                    && (x - px).abs() <= GetSystemMetrics(SM_CXDOUBLECLK)
                    && (y - py).abs() <= GetSystemMetrics(SM_CYDOUBLECLK)
                {
                    PostMessageW(self.hwnd, OPEN, 0, 0);
                    return;
                }
                self.play();
            }
            self.click = Some((Instant::now(), x, y));
            SetTimer(self.hwnd, CLICK, interval, None);
        }
    }
}
fn present(hwnd: HWND, surface: &Surface) -> ::windows::core::Result<()> {
    let size = SIZE {
        cx: surface.width,
        cy: surface.height,
    };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
        BlendFlags: 0,
    };
    // SAFETY: this copies the pixels from the surface's live DIB before returning.
    unsafe {
        if UpdateLayeredWindow(
            hwnd,
            null_mut(),
            null(),
            &size,
            surface.dc(),
            &POINT::default(),
            0,
            &blend,
            ULW_ALPHA,
        ) == 0
        {
            return Err(::windows::core::Error::from_thread());
        }
    }
    Ok(())
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // STATIC returns HTTRANSPARENT unless explicitly overridden. Let Windows
    // route clicks on painted pixels to us. Layered alpha-zero pixels pass through.
    if msg == WM_NCHITTEST {
        return HTCLIENT as LRESULT;
    }
    // Do not keep a RefCell borrow across destruction or WebView creation. Both
    // can synchronously dispatch more messages on this same thread.
    let current = || {
        ACTIVE.with(|s| {
            s.try_borrow()
                .ok()
                .and_then(|w| w.as_ref().filter(|w| w.hwnd == hwnd).map(|w| w.app.clone()))
        })
    };
    if matches!(msg, WM_CLOSE | OPEN) {
        if let Some(app) = current() {
            if msg == OPEN {
                windows::show_settings(&app)
            } else if let Err(e) = windows::change_countdown_visibility(&app, Some(false)) {
                log_error(&app, e)
            }
        }
        return 0;
    }
    if matches!(msg, WM_RBUTTONDOWN | WM_RBUTTONUP | WM_CONTEXTMENU) {
        return 0;
    }
    // Resume and display resets can invalidate the target without a DPI change.
    // Let the normal frame path check it after Windows finishes the broadcast.
    if msg == WM_DISPLAYCHANGE
        || (msg == WM_POWERBROADCAST
            && matches!(
                wp as u32,
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL
            ))
    {
        // SAFETY: post to the subclassed HWND; no pointer crosses the message queue.
        unsafe {
            PostMessageW(hwnd, REDRAW, 0, 0);
            return DefSubclassProc(hwnd, msg, wp, lp);
        }
    }
    // SAFETY: subclass is installed only on the current thread's widget.
    unsafe {
        let mut fallback = None;
        let handled = ACTIVE.with(|slot| {
            let Ok(mut active) = slot.try_borrow_mut() else {
                return false;
            };
            let Some(w) = active.as_mut().filter(|w| w.hwnd == hwnd) else {
                return false;
            };
            let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
            if let Some(g) = &mut w.game {
                match msg {
                    WM_LBUTTONDOWN | WM_LBUTTONDBLCLK
                        if y < w.surface.height - 27 * w.surface.dpi as i32 / 96 =>
                    {
                        if x >= w.surface.width - 18 * w.surface.dpi as i32 / 96
                            && y < 20 * w.surface.dpi as i32 / 96
                        {
                            w.game = None;
                            w.previous = None;
                        } else {
                            g.press();
                            if g.charging.is_some() {
                                SetCapture(hwnd);
                            }
                        }
                        PostMessageW(hwnd, REDRAW, 0, 0);
                        return true;
                    }
                    WM_LBUTTONUP if w.grip.is_none() => {
                        g.release(&w.app);
                        if GetCapture() == hwnd {
                            ReleaseCapture();
                        }
                        PostMessageW(hwnd, REDRAW, 0, 0);
                        return true;
                    }
                    WM_CAPTURECHANGED | WM_CANCELMODE | WM_KILLFOCUS if w.grip.is_none() => {
                        g.charging = None;
                        if GetCapture() == hwnd {
                            ReleaseCapture();
                        }
                        return true;
                    }
                    WM_KEYDOWN if wp == VK_ESCAPE as usize => {
                        w.game = None;
                        if GetCapture() == hwnd {
                            ReleaseCapture();
                        }
                        w.grip = None;
                        w.previous = None;
                        PostMessageW(hwnd, REDRAW, 0, 0);
                        return true;
                    }
                    WM_MOUSEMOVE if g.charging.is_some() => return true,
                    _ => {}
                }
            }
            match msg {
                WM_TIMER if wp == CLOCK => (),
                WM_TIMER if wp == CLICK => {
                    KillTimer(hwnd, CLICK);
                    if w.click.take().is_some() {
                        w.play();
                    }
                }
                REDRAW => (),
                WM_SETTINGCHANGE => {
                    w.motion = motion_enabled();
                    if !w.motion {
                        w.animation = None
                    }
                }
                WM_DPICHANGED => {
                    let at = &*(lp as *const RECT);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        at.left,
                        at.top,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    PostMessageW(hwnd, REDRAW, 0, 0);
                    return true;
                }
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    let scale = w.surface.dpi as i32;
                    if w.hover
                        && x >= w.surface.width - 17 * scale / 96
                        && y >= w.surface.height - 27 * scale / 96
                    {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                        return true;
                    }
                    w.grip = Some((x, y));
                    w.dragged = false;
                    SetCapture(hwnd);
                }
                WM_MOUSEMOVE => {
                    if let Some((a, b)) = w.grip {
                        let (dx, dy) = (x - a, y - b);
                        if !w.dragged
                            && f64::from(dx).hypot(f64::from(dy))
                                < DRAG_LIMIT * f64::from(w.surface.dpi) / 96.
                        {
                            return true;
                        }
                        w.dragged = true;
                        let mut pos = POINT::default();
                        if ClientToScreen(hwnd, &mut pos) != 0 {
                            SetWindowPos(
                                hwnd,
                                null_mut(),
                                pos.x + dx,
                                pos.y + dy,
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                            );
                        }
                        return true;
                    }
                    if w.hover {
                        return true;
                    }
                    w.hover = true;
                    TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    });
                }
                WM_MOUSELEAVE => w.hover = false,
                WM_LBUTTONUP | WM_CAPTURECHANGED if w.grip.take().is_some() => {
                    if GetCapture() == hwnd {
                        ReleaseCapture();
                    }
                    if w.dragged {
                        if let Err(e) = w.save_position() {
                            log_error(&w.app, e)
                        }
                    } else if msg == WM_LBUTTONUP {
                        w.click(x, y)
                    }
                }
                WM_KEYDOWN if wp == VK_RETURN as usize => {
                    PostMessageW(hwnd, OPEN, 0, 0);
                    return true;
                }
                WM_KEYDOWN if wp == VK_ESCAPE as usize => {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    return true;
                }
                _ => return false,
            }
            // Only the retry timer advances an outage. Mouse events must not
            // exhaust the retries or repeatedly rebuild a failing target.
            if w.failed_frames > 0 && !(msg == WM_TIMER && wp == CLOCK) {
                return true;
            }
            match w.draw() {
                Ok(()) => w.failed_frames = 0,
                Err(error) => {
                    w.failed_frames = w.failed_frames.saturating_add(1);
                    let delay = if w.failed_frames < FALLBACK_AFTER {
                        1000
                    } else {
                        5000
                    };
                    if SetTimer(hwnd, CLOCK, delay, None) == 0 && w.failed_frames < FALLBACK_AFTER {
                        w.failed_frames = FALLBACK_AFTER;
                    }
                    if w.failed_frames == FALLBACK_AFTER {
                        fallback = Some((w.app.clone(), error));
                    }
                }
            }
            true
        });
        if let Some((app, error)) = fallback {
            // WebView creation pumps messages. Only retire this HWND, and
            // only after its replacement is visible. A failed fallback leaves
            // the slow native retry running without a log or WebView loop.
            match windows::fallback_countdown(&app) {
                Ok(_) if current().is_some() => {
                    hide();
                    log_error(&app, format!("原生悬浮窗绘制失败，已切换兼容显示：{error}"));
                }
                Err(e) => log_error(
                    &app,
                    format!("原生悬浮窗绘制失败：{error}。兼容显示失败：{e}"),
                ),
                Ok(stale) => {
                    // Hidden or replaced during WebView startup.
                    let _ = stale.destroy();
                }
            }
            return 0;
        }
        if handled {
            0
        } else {
            DefSubclassProc(hwnd, msg, wp, lp)
        }
    }
}

pub(crate) fn start_game(app: &tauri::AppHandle) -> Result<(), String> {
    let record = crate::extras::get(app)?.record.unwrap_or_default();
    ACTIVE.with_borrow_mut(|active| {
        let w = active
            .as_mut()
            .filter(|w| w.look.skin == Skin::Chick)
            .ok_or("请先启用鸡哥原生悬浮窗")?;
        w.previous = None;
        w.click = None;
        w.animation = None;
        w.grip = None;
        w.speech = None;
        w.game = Some(crate::court::Game {
            record,
            ..Default::default()
        });
        // SAFETY: post only to the active widget, on the owning thread.
        unsafe {
            KillTimer(w.hwnd, CLICK);
            PostMessageW(w.hwnd, REDRAW, 0, 0);
        }
        Ok(())
    })
}
