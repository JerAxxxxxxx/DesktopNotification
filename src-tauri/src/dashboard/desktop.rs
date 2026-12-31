use super::{
    draw::Canvas,
    view::{Hit, View},
};
use ::windows::core::{Error, Result};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Controls::{EM_SETLIMITTEXT, EM_SETSEL, WM_MOUSELEAVE},
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
thread_local! {
 static WINDOW:Cell<HWND>=const{Cell::new(null_mut())};
 static HOST:RefCell<Option<tauri::AppHandle>>=const{RefCell::new(None)};
 static EDITOR:RefCell<Option<Edit>>=const{RefCell::new(None)};
 static VIEW:RefCell<View>=RefCell::new(View::default());
 static CANVAS:RefCell<Option<Canvas>>=const{RefCell::new(None)};
}
const CLICK: u32 = WM_APP + 1;
const FAIL: u32 = WM_APP + 2;
const REFIT: u32 = WM_APP + 3;
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn host() -> Option<tauri::AppHandle> {
    HOST.with_borrow(Clone::clone)
}
pub fn shutdown() {
    unsafe {
        let h = WINDOW.get();
        if !h.is_null() {
            DestroyWindow(h);
        }
        HOST.take();
    }
}
pub fn notify(app: &tauri::AppHandle, text: String) {
    let _ = app.run_on_main_thread(move || {
        VIEW.with_borrow_mut(|v| v.note(&text));
        if !WINDOW.get().is_null() {
            sync();
            refresh(WINDOW.get());
        }
    });
}
fn sync() {
    if let Some(app) = host() {
        use tauri::Manager;
        if let Ok(snapshot) = crate::commands::get_snapshot(app.state()) {
            let prefs = crate::extras::get(&app);
            VIEW.with_borrow_mut(|v| v.sync(snapshot, prefs));
        }
    }
}
fn input(hwnd: HWND, i: usize) {
    match Edit::start(hwnd, i) {
        Ok(edit) => {
            EDITOR.replace(Some(edit));
        }
        Err(e) => VIEW.with_borrow_mut(|v| v.note(&e.to_string())),
    }
}
fn click(hwnd: HWND, lp: LPARAM) {
    if let Some(edit) = EDITOR.take() {
        edit.commit();
    }
    unsafe {
        SetFocus(hwnd);
    }
    if let Some(h) = hit(hwnd, lp) {
        if let Hit::Field(i) = h {
            input(hwnd, i);
        } else {
            let menu = VIEW.with_borrow(|v| v.options(h));
            let index = menu.map_or(Some(0), |(options, selected)| {
                select(hwnd, options, selected, lp)
            });
            if let (Some(i), Some(app)) = (index, host()) {
                if let Err(e) = super::dispatch(&app, h, i) {
                    VIEW.with_borrow_mut(|v| v.note(&e));
                }
                sync();
            }
        }
    }
    refresh(hwnd);
}
fn key(hwnd: HWND, k: u16) {
    let old = EDITOR.take();
    let next = old.as_ref().map_or(0, |e| (e.index + 1) % 3);
    if let Some(e) = old {
        if k != VK_ESCAPE {
            e.commit();
        }
        drop(e);
        unsafe {
            SetFocus(hwnd);
        }
    } else if k == VK_ESCAPE {
        if VIEW.with_borrow(|v| v.browsing() || v.more) {
            VIEW.with_borrow_mut(|v| v.choose(Hit::Back, 0));
        } else {
            unsafe {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
    }
    if VIEW.with_borrow(View::browsing) {
        VIEW.with_borrow_mut(|v| match k {
            VK_LEFT => v.move_selection(-1),
            VK_RIGHT => v.move_selection(1),
            VK_UP => v.move_selection(-7),
            VK_DOWN => v.move_selection(7),
            VK_HOME => v.choose(Hit::OpenCalendar, 0),
            _ => (),
        });
    } else if k == VK_TAB {
        input(
            hwnd,
            if VIEW.with_borrow(|v| v.more) {
                3
            } else {
                next
            },
        );
    }
    refresh(hwnd);
}
unsafe extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: forward only navigation keys, letting the system edit handle IME and text.
    unsafe {
        if msg == WM_KEYDOWN && matches!(wp as u16, VK_ESCAPE | VK_TAB | VK_RETURN) {
            PostMessageW(GetParent(hwnd), WM_KEYDOWN, wp, lp);
            return 0;
        }
        if msg == WM_CHAR && matches!(wp as u16, VK_ESCAPE | VK_TAB | VK_RETURN) {
            return 0;
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}
pub fn read<T>(f: impl FnOnce(&View) -> T) -> T {
    VIEW.with_borrow(f)
}
pub fn change<T>(f: impl FnOnce(&mut View) -> T) -> T {
    VIEW.with_borrow_mut(f)
}
fn paint(hwnd: HWND, dc: HDC) -> Result<()> {
    let mut area = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut area);
    }
    if area.right == 0 || area.bottom == 0 {
        return Ok(());
    }
    CANVAS.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = Some(Canvas::new(area.right as u32, area.bottom as u32)?);
        }
        let c = slot.as_mut().unwrap();
        c.begin(dc, area.right, area.bottom)?;
        let scene = VIEW.with_borrow_mut(|v| v.draw(c));
        c.end()?;
        let animating =
            VIEW.with_borrow(|v| !v.browsing() && if v.more { v.animating() } else { c.moving() });
        unsafe {
            if animating {
                SetTimer(hwnd, 2, 32, None);
            } else {
                KillTimer(hwnd, 2);
            }
        }
        scene
    })
}
fn client_scale(hwnd: HWND) -> Option<(f32, f32)> {
    let mut r = RECT::default();
    // SAFETY: this only queries the window currently processing a message.
    let ok = unsafe { GetClientRect(hwnd, &mut r) };
    (ok != 0 && r.right > 0 && r.bottom > 0)
        .then_some((r.right as f32 / 820., r.bottom as f32 / 670.))
}
fn hit(hwnd: HWND, lp: LPARAM) -> Option<Hit> {
    let (sx, sy) = client_scale(hwnd)?;
    VIEW.with_borrow(|v| v.hit(lp as i16 as f32 / sx, (lp >> 16) as i16 as f32 / sy))
}
fn refresh(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}
// All window and edit messages are delivered on this one thread. Nested native
// menus and focus changes run after returning from the paint/borrow scopes.
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            CLICK => {
                click(hwnd, lp);
                0
            }
            FAIL => {
                DestroyWindow(hwnd);
                if let Some(app) = host() {
                    crate::windows::show_web_settings(&app);
                }
                0
            }
            WM_CLOSE => {
                if let Some(edit) = EDITOR.take() {
                    edit.commit();
                }
                remember(hwnd);
                DestroyWindow(hwnd);
                0
            }
            WM_MOVE if !WINDOW.get().is_null() && IsIconic(hwnd) == 0 => {
                remember(hwnd);
                0
            }
            WM_KEYDOWN => {
                key(hwnd, wp as u16);
                0
            }
            WM_DESTROY => {
                // Direct2D and DirectWrite must be released before Windows tears down DLLs.
                CANVAS.with_borrow_mut(|slot| *slot = None);
                WINDOW.set(null_mut());
                EDITOR.take();
                VIEW.with_borrow_mut(|v| {
                    v.hover = None;
                    v.choose(Hit::Back, 0);
                });
                0
            }
            WM_ERASEBKGND => 1,
            WM_SIZE => {
                CANVAS.with_borrow_mut(|c| *c = None);
                if let Some(mut edit) = EDITOR.take() {
                    edit.layout(hwnd);
                    EDITOR.replace(Some(edit));
                }
                refresh(hwnd);
                0
            }
            REFIT => {
                recover_window(hwnd);
                0
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                PostMessageW(hwnd, REFIT, 0, 0);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_DPICHANGED => {
                let r = *(lp as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                PostMessageW(hwnd, REFIT, 0, 0);
                0
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                if paint(hwnd, ps.hdc).is_err() {
                    CANVAS.with_borrow_mut(|c| *c = None);
                    if paint(hwnd, ps.hdc).is_err() {
                        PostMessageW(hwnd, FAIL, 0, 0);
                    }
                }
                EndPaint(hwnd, &ps);
                0
            }
            WM_TIMER => {
                if wp == 2 {
                    KillTimer(hwnd, 2);
                    if IsIconic(hwnd) == 0 {
                        refresh(hwnd);
                    }
                } else if IsIconic(hwnd) == 0 && VIEW.with_borrow(View::needs_tick) {
                    sync();
                    refresh(hwnd);
                }
                0
            }
            WM_LBUTTONDOWN => {
                PostMessageW(hwnd, CLICK, wp, lp);
                0
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE => {
                let next = if msg == WM_MOUSEMOVE {
                    hit(hwnd, lp)
                } else {
                    None
                };
                if next.is_some() {
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if matches!(next, Some(Hit::Field(_))) {
                            IDC_IBEAM
                        } else {
                            IDC_HAND
                        },
                    ));
                    TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        ..Default::default()
                    });
                }
                VIEW.with_borrow_mut(|v| {
                    if next != v.hover {
                        v.hover = next;
                        refresh(hwnd);
                    }
                });
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

struct Edit {
    handle: HWND,
    font: HFONT,
    index: usize,
}
impl Drop for Edit {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.handle) != 0 {
                DestroyWindow(self.handle);
            }
            DeleteObject(self.font);
        }
    }
}
impl Edit {
    fn start(hwnd: HWND, index: usize) -> Result<Self> {
        let text = VIEW.with_borrow(|v| {
            let s = &v.form.draft;
            wide(&match index {
                0 => s.start_time.clone(),
                1 => s.end_time.clone(),
                2 => v.form.interval_text(),
                _ => s.message.clone(),
            })
        });
        // Native edit control provides clipboard, selection, caret and keyboard handling.
        unsafe {
            let handle = CreateWindowExW(
                0,
                w!("EDIT"),
                text.as_ptr(),
                WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
                0,
                0,
                0,
                0,
                hwnd,
                null_mut(),
                null_mut(),
                null(),
            );
            if handle.is_null() {
                return Err(Error::from_thread());
            }
            let mut editor = Self {
                handle,
                font: null_mut(),
                index,
            };
            if SetWindowSubclass(handle, Some(edit_proc), 1, 0) == 0 {
                return Err(Error::from_thread());
            }
            editor.layout(hwnd);
            SendMessageW(
                handle,
                EM_SETLIMITTEXT,
                match index {
                    2 => 4,
                    3 => 400,
                    _ => 5,
                },
                0,
            );
            SetFocus(handle);
            SendMessageW(handle, EM_SETSEL, 0, -1);
            Ok(editor)
        }
    }
    fn layout(&mut self, hwnd: HWND) {
        let Some((sx, sy)) = client_scale(hwnd) else {
            return;
        };
        let px = |n: i32| (n as f32 * sx).round() as i32;
        let py = |n: i32| (n as f32 * sy).round() as i32;
        let msg = self.index == 3;
        // Keep the EDIT HWND, selection, IME and unsaved text across DPI changes.
        unsafe {
            MoveWindow(
                self.handle,
                px(if msg {
                    52
                } else {
                    47 + 150 * self.index as i32
                }),
                py(if msg { 372 } else { 403 }),
                px(if msg { 306 } else { 86 }),
                py(23),
                1,
            );
            let font = CreateFontW(
                -py(16),
                0,
                0,
                0,
                500,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                0,
                0,
                ANTIALIASED_QUALITY.into(),
                0,
                w!("Microsoft YaHei UI"),
            );
            if !font.is_null() {
                SendMessageW(self.handle, WM_SETFONT, font as usize, 1);
                if !self.font.is_null() {
                    DeleteObject(self.font);
                }
                self.font = font;
            }
        }
    }
    fn commit(&self) {
        let mut buf = [0u16; 401];
        let n = unsafe { GetWindowTextW(self.handle, buf.as_mut_ptr(), 401) };
        let mut val = String::from_utf16_lossy(&buf[..n as usize]);
        VIEW.with_borrow_mut(|v| {
            if self.index < 2 && val.len() == 4 && val.bytes().all(|b| b.is_ascii_digit()) {
                val.insert(2, ':');
            }
            let s = &mut v.form.draft;
            match self.index {
                0 => s.start_time = val,
                1 => s.end_time = val,
                3 => s.message = val,
                _ => v.form.edit_interval(val),
            }
        })
    }
}
fn select(hwnd: HWND, options: Vec<String>, selected: usize, lp: LPARAM) -> Option<usize> {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for (i, title) in options.iter().enumerate() {
            AppendMenuW(
                menu,
                if i == selected { MF_CHECKED } else { MF_STRING },
                i + 1,
                wide(title).as_ptr(),
            );
        }
        let mut p = POINT {
            x: lp as i16 as i32,
            y: (lp >> 16) as i16 as i32,
        };
        ClientToScreen(hwnd, &mut p);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            p.x,
            p.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        (id as usize).checked_sub(1)
    }
}

fn window_size(work: RECT, dpi: u32) -> Result<(i32, i32)> {
    // An empty client rectangle gives the actual non-client margins at this DPI.
    let mut border = RECT::default();
    if unsafe { AdjustWindowRectExForDpi(&mut border, STYLE, 0, 0, dpi) } == 0 {
        return Err(Error::from_thread());
    }
    let (bw, bh) = (border.right - border.left, border.bottom - border.top);
    let scale = (dpi as f32 / 96.)
        .min((work.bottom - work.top - bh) as f32 / 670.)
        .min((work.right - work.left - bw) as f32 / 820.);
    if scale <= 0. {
        return Err(Error::empty());
    }
    Ok((
        (820. * scale).round() as i32 + bw,
        (670. * scale).round() as i32 + bh,
    ))
}

// The invisible resize border may extend just beyond a maximized work area.
fn recovered_position(r: RECT, work: RECT) -> Option<(i32, i32)> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let x = r.left.clamp(work.left, (work.right - w).max(work.left));
    let y = r.top.clamp(work.top, (work.bottom - h).max(work.top));
    (x.abs_diff(r.left) > 12 || y.abs_diff(r.top) > 12).then_some((x, y))
}

fn recover_window(hwnd: HWND) {
    // SAFETY: use the live settings HWND on its owner thread. Repositioning may
    // synchronously send WM_MOVE, so don't hold the settings lock here.
    unsafe {
        let mut rect = RECT::default();
        if IsIconic(hwnd) != 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let Ok((w, h)) = window_size(info.rcWork, GetDpiForWindow(hwnd)) else {
            return;
        };
        let target = RECT {
            right: rect.left + w,
            bottom: rect.top + h,
            ..rect
        };
        let position = recovered_position(target, info.rcWork);
        if position.is_some() || target.right != rect.right || target.bottom != rect.bottom {
            let (x, y) = position.unwrap_or((rect.left, rect.top));
            SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        }
    }
}

fn remember(hwnd: HWND) {
    let Some(app) = host() else { return };
    if unsafe { IsIconic(hwnd) } != 0 {
        return;
    }
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut r) } == 0 {
        return;
    }
    crate::windows::remember_native(&app, r.left, r.top, r.right - r.left, r.bottom - r.top);
}
pub fn show(app: &tauri::AppHandle) -> Result<()> {
    // SAFETY: register a private class. The win32 loop owns one top-level HWND and at most one edit.
    unsafe {
        HOST.replace(Some(app.clone()));
        sync();
        let current = WINDOW.get();
        if !current.is_null() {
            if IsIconic(current) != 0 {
                ShowWindow(current, SW_RESTORE);
            }
            recover_window(current);
            SetForegroundWindow(current);
            refresh(current);
            return Ok(());
        }
        let class = w!("OffworkNativeSettings");
        let module = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null());
        let wc = WNDCLASSW {
            hInstance: module,
            lpfnWndProc: Some(proc),
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(module, IDI_APPLICATION),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(Error::from_thread());
        }
        let dpi = GetDpiForSystem();
        let mut work = RECT::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) == 0 {
            return Err(Error::from_thread());
        }
        let (w, h) = window_size(work, dpi)?;
        let (x, y) = crate::windows::native_position(app, w, h, dpi).unwrap_or((
            (work.left + work.right - w) / 2,
            (work.top + work.bottom - h) / 2,
        ));
        let hwnd = CreateWindowExW(
            0,
            class,
            w!("下班啦 · 提醒设置"),
            STYLE,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            return Err(Error::from_thread());
        }
        WINDOW.set(hwnd);
        recover_window(hwnd);
        if SetTimer(hwnd, 1, 1000, None) == 0 {
            DestroyWindow(hwnd);
            return Err(Error::from_thread());
        }
        ShowWindow(hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(hwnd);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_dpi_settings_fit_small_work_areas_including_title_and_borders() {
        for dpi in [96, 120, 144, 192, 240] {
            let work = RECT {
                left: -1280,
                top: 40,
                right: 0,
                bottom: 720,
            };
            let (w, h) = window_size(work, dpi).unwrap();
            assert!(w <= 1280 && h <= 680 && w > 600 && h > 500);
        }
    }
    #[test]
    fn unreachable_settings_are_restored_without_moving_visible_windows() {
        let screen = RECT {
            left: -1920,
            top: 40,
            right: 0,
            bottom: 1080,
        };
        let window = |x, y| RECT {
            left: x,
            top: y,
            right: x + 900,
            bottom: y + 760,
        };
        assert!(recovered_position(window(-1500, 70), screen).is_none());
        assert!(recovered_position(window(-1928, 32), screen).is_none());
        for lost in [window(100, 90), window(-1000, -740), window(-30, 1000)] {
            let (x, y) = recovered_position(lost, screen).unwrap();
            assert!(x >= -1920 && y >= 40 && x + 900 <= 0 && y + 760 <= 1080);
        }
    }
}
