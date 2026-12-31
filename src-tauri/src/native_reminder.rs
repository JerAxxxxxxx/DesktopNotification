//! Windows reminder card. The tray and scheduler need no browser process.
use super::{
    commands, log_error,
    model::{Settings, clock},
    reminder_lifetime::{CardKind, ReminderCard, VISIBLE_FOR},
    scheduler::Schedule,
    windows::{reminder_monitor, show_settings},
};
use ::windows::Win32::Graphics::{
    Direct2D::{Common::*, *},
    Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    Gdi::HDC as WindowsDC,
};
use std::{cell::RefCell, ptr::null_mut, time::Instant};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::SystemServices::{SS_NOPREFIX, SS_WHITERECT},
        UI::{
            Controls::{
                DRAWITEMSTRUCT, EM_GETLINECOUNT, EM_GETRECT, EM_LINEINDEX, EM_POSFROMCHAR,
                EM_SETMARGINS, EM_SETRECT, ODS_FOCUS, ODS_SELECTED, ShowScrollBar,
            },
            Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_ESCAPE, VK_SHIFT, VK_TAB},
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const PRIMARY: i32 = 1;
const LATER: i32 = 2;
const SETTINGS: i32 = 3;
const CLOSE: i32 = 4;
const TITLE: i32 = 5;
const MESSAGE: i32 = 6;
const FOOTER: i32 = 7;

struct Popup {
    deadline: Instant,
    schedule: Schedule,
    later: bool,
    bar: i32,
    hwnd: HWND,
    fonts: [HFONT; 3],
    buttons: Option<ID2D1DCRenderTarget>,
    app: tauri::AppHandle,
    id: u32,
    kind: CardKind,
}

// All creation, button handling and dismissal run on Tauri's window thread.
thread_local! {
    static ACTIVE: RefCell<Option<Popup>> = const { RefCell::new(None) };
}

impl Drop for Popup {
    fn drop(&mut self) {
        // SAFETY: the parent owns its controls. Destroy them before their fonts.
        unsafe {
            DestroyWindow(self.hwnd);
            for font in self.fonts {
                DeleteObject(font);
            }
        }
    }
}

pub(super) fn hide() {
    let previous = ACTIVE.with(|slot| slot.take());
    drop(previous);
}

fn wide(s: &str) -> Vec<u16> {
    s.replace('\0', " ").encode_utf16().chain([0]).collect()
}

fn card_family(preferred: &str) -> &str {
    unsafe extern "system" fn found(
        _: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        data: LPARAM,
    ) -> i32 {
        // SAFETY: EnumFontFamiliesW calls this synchronously with our local flag.
        unsafe { *(data as *mut bool) = true };
        0
    }
    // CreateFontW alone can silently substitute a different system font.
    let name = wide(preferred);
    let mut installed = false;
    unsafe {
        let dc = GetDC(null_mut());
        if !dc.is_null() {
            EnumFontFamiliesW(
                dc,
                name.as_ptr(),
                Some(found),
                (&raw mut installed) as LPARAM,
            );
            ReleaseDC(null_mut(), dc);
        }
    }
    if installed {
        preferred
    } else {
        "Microsoft YaHei UI"
    }
}

#[test]
fn reminder_uses_installed_family_and_falls_back_for_missing_fonts() {
    assert_eq!(card_family("Arial"), "Arial");
    assert_eq!(card_family("Offwork Missing Font"), "Microsoft YaHei UI");
}

fn win_error() -> String {
    format!("无法显示提醒：{}", std::io::Error::last_os_error())
}

fn accent(kind: CardKind) -> u32 {
    // COLORREF (BGR). Dark shades preserve contrast with white button text.
    match kind {
        CardKind::Sedentary => 0x657522,
        CardKind::Offwork {
            overtime_minutes: 0,
        } => 0x284abd,
        CardKind::Offwork { .. } => 0x0c6098,
        CardKind::WrapUp { .. } => 0x4855ac,
        CardKind::Preview => 0x73665d,
    }
}

pub(super) fn show(
    app: &tauri::AppHandle,
    card: &ReminderCard,
    settings: &Settings,
    deadline: Instant,
) -> Result<(), String> {
    let schedule = settings.schedule()?;
    let defer = card.kind.can_defer(&schedule, clock().second);
    let monitor = reminder_monitor(app)
        .map_err(|e| e.to_string())?
        .ok_or("未找到显示器")?;
    let area = monitor.work_area();
    let px = |n: i32| (f64::from(n) * monitor.scale_factor()).round() as i32;
    let title = match card.kind {
        CardKind::WrapUp { .. } => "准备收尾啦",
        CardKind::Preview => "测试提醒",
        CardKind::Sedentary => "起来活动一下",
        CardKind::Offwork {
            overtime_minutes: 0,
        } => "下班时间到了",
        CardKind::Offwork { .. } => "加班提醒",
    };
    let (primary, later) = match card.kind {
        CardKind::WrapUp { .. } => ("知道了", None),
        CardKind::Sedentary if !defer => ("今天辛苦了", None),
        CardKind::Sedentary => ("知道了", Some("5 分钟后".to_string())),
        _ => (
            "暂停今日下班提醒",
            Some(if defer {
                format!("{} 分钟后提醒", card.interval_minutes)
            } else {
                "知道了".into()
            }),
        ),
    };

    hide();
    // SAFETY: built-in classes copy the UTF-16 strings during creation.
    // Popup owns all handles from creation until replacement, failure or hide.
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("STATIC"),
            w!("下班啦 · 提醒"),
            WS_POPUP | WS_CLIPCHILDREN | SS_WHITERECT,
            area.position.x + (area.size.width as i32 - px(340)).max(0),
            area.position.y + (area.size.height as i32 - px(184)).max(0),
            px(320),
            px(164),
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if hwnd.is_null() {
            return Err(win_error());
        }
        let family = wide(card_family("JetBrains Maple Mono"));
        let font = |size, weight| {
            CreateFontW(
                -px(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                0,
                0,
                ANTIALIASED_QUALITY.into(),
                0,
                family.as_ptr(),
            )
        };
        let popup = Popup {
            schedule,
            deadline,
            later: defer,
            bar: px(3),
            hwnd,
            app: app.clone(),
            id: card.id,
            kind: card.kind,
            fonts: [font(15, 600), font(14, 400), font(12, 400)],
            buttons: button_target().ok(),
        };
        if SetWindowSubclass(hwnd, Some(window_proc), 1, 0) == 0 {
            return Err(win_error());
        }
        let control =
            |id, label: &str, [x, y, width, height]: [i32; 4], font| -> Result<(), String> {
                let (class, style) = match id {
                    MESSAGE => (
                        w!("EDIT"),
                        (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32
                            | WS_VSCROLL
                            | WS_TABSTOP,
                    ),
                    TITLE | FOOTER => (w!("STATIC"), SS_NOPREFIX),
                    _ => (w!("BUTTON"), BS_OWNERDRAW as u32 | WS_TABSTOP),
                };
                let child = CreateWindowExW(
                    0,
                    class,
                    wide(if id == MESSAGE { "" } else { label }).as_ptr(),
                    WS_VISIBLE | WS_CHILD | style,
                    px(x),
                    px(y),
                    px(width),
                    px(height),
                    hwnd,
                    id as HMENU,
                    null_mut(),
                    null_mut(),
                );
                if child.is_null() {
                    return Err(win_error());
                }
                SendMessageW(child, WM_SETFONT, font as usize, 0);
                if id == MESSAGE {
                    // EDIT can retain the initial line breaks after a margin
                    // change. Set the text only after the full width is available.
                    ShowScrollBar(child, SB_VERT, 0);
                    SendMessageW(
                        child,
                        EM_SETMARGINS,
                        (EC_LEFTMARGIN | EC_RIGHTMARGIN) as WPARAM,
                        0,
                    );
                    if SetWindowTextW(child, wide(label).as_ptr()) == 0 {
                        return Err(win_error());
                    }
                    if SendMessageW(child, EM_GETLINECOUNT, 0, 0) > 2 {
                        ShowScrollBar(child, SB_VERT, 1);
                        // Clip at the actual third line so fractional DPI and font
                        // metrics never leave half a row above the buttons.
                        let mut text = RECT::default();
                        SendMessageW(child, EM_GETRECT, 0, (&raw mut text) as LPARAM);
                        let third = SendMessageW(child, EM_LINEINDEX, 2, 0);
                        let pos = SendMessageW(child, EM_POSFROMCHAR, third as WPARAM, 0);
                        let y = (pos as i32) >> 16;
                        if y > text.top && y < text.bottom {
                            text.bottom = y;
                            SendMessageW(child, EM_SETRECT, 0, (&raw const text) as LPARAM);
                        }
                    }
                }
                if style & WS_TABSTOP != 0 && SetWindowSubclass(child, Some(key_proc), 1, 0) == 0 {
                    return Err(win_error());
                }
                Ok(())
            };
        let [bold, button, small] = popup.fonts;
        control(TITLE, title, [15, 10, 245, 24], bold)?;
        control(CLOSE, "×", [278, 5, 34, 30], bold)?;
        control(
            MESSAGE,
            &card.message.replace("\r\n", "\n").replace('\n', "\r\n"),
            [15, 39, 290, 48],
            bold,
        )?;
        control(
            PRIMARY,
            primary,
            [13, 94, if later.is_some() { 145 } else { 294 }, 32],
            button,
        )?;
        if let Some(label) = later {
            control(LATER, &label, [165, 94, 142, 32], button)?;
        }
        if card.kind == CardKind::Preview {
            control(FOOTER, "预览操作仅关闭此卡片", [15, 136, 200, 21], small)?;
        }
        control(SETTINGS, "打开设置  ›", [227, 130, 83, 29], small)?;
        ACTIVE.with(|slot| slot.replace(Some(popup)));
        SetTimer(hwnd, 1, 100, None);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if IsWindowVisible(hwnd) == 0 {
            hide();
            return Err("提醒窗口未显示".into());
        }
    }
    Ok(())
}

fn handle_button(hwnd: HWND, button: i32) {
    let active = ACTIVE.with(|slot| {
        slot.borrow().as_ref().filter(|p| p.hwnd == hwnd).map(|p| {
            (
                p.app.clone(),
                p.id,
                p.kind,
                p.kind.can_defer(&p.schedule, clock().second),
            )
        })
    });
    let Some((app, id, kind, defer)) = active else {
        return;
    };
    let action = match (button, kind) {
        (SETTINGS, _) => {
            show_settings(&app);
            return;
        }
        (CLOSE, _) | (PRIMARY, CardKind::Sedentary | CardKind::WrapUp { .. }) => "dismiss",
        (LATER, _) if !defer => "dismiss",
        (LATER, CardKind::Sedentary) => "snoozeSedentary",
        (PRIMARY, _) => "pause",
        (LATER, _) => "snooze",
        _ => return,
    };
    if let Err(error) = commands::card_action(&app, id, action) {
        log_error(&app, error.clone());
        // SAFETY: a failed save leaves the original card open.
        unsafe {
            SetDlgItemTextW(hwnd, MESSAGE, wide(&error).as_ptr());
            ShowScrollBar(GetDlgItem(hwnd, MESSAGE), SB_VERT, 1);
        }
    }
}

unsafe extern "system" fn key_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: only installed on this popup's focusable children.
    unsafe {
        if msg == WM_KEYDOWN {
            match wp as u16 {
                VK_ESCAPE => {
                    PostMessageW(GetParent(hwnd), WM_CLOSE, 0, 0);
                    return 0;
                }
                VK_TAB => {
                    let next = GetNextDlgTabItem(
                        GetParent(hwnd),
                        hwnd,
                        (GetKeyState(VK_SHIFT.into()) < 0) as i32,
                    );
                    if !next.is_null() {
                        SetFocus(next);
                    }
                    return 0;
                }
                _ => (),
            }
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: Win32 supplies the child HWND, DC and DRAWITEMSTRUCT for the
    // duration of the corresponding synchronous control messages.
    unsafe {
        match msg {
            WM_TIMER if wp == 1 => {
                let update = ACTIVE.with(|slot| {
                    let mut guard = slot.try_borrow_mut().ok()?;
                    let p = guard.as_mut().filter(|p| p.hwnd == hwnd)?;
                    let expired = p.later && !p.kind.can_defer(&p.schedule, clock().second);
                    if expired {
                        p.later = false;
                    }
                    Some((p.bar, expired, p.kind))
                });
                if let Some((bar, expired, kind)) = update {
                    let mut rect = RECT::default();
                    GetClientRect(hwnd, &mut rect);
                    rect.top = rect.bottom - bar;
                    InvalidateRect(hwnd, &rect, 0);
                    if expired {
                        if kind == CardKind::Sedentary {
                            ShowWindow(GetDlgItem(hwnd, LATER), SW_HIDE);
                            SetDlgItemTextW(hwnd, PRIMARY, w!("今天辛苦了"));
                            let mut bounds = RECT::default();
                            GetWindowRect(GetDlgItem(hwnd, PRIMARY), &mut bounds);
                            let mut pos = POINT {
                                x: bounds.left,
                                y: bounds.top,
                            };
                            ScreenToClient(hwnd, &mut pos);
                            MoveWindow(
                                GetDlgItem(hwnd, PRIMARY),
                                pos.x,
                                pos.y,
                                rect.right - 2 * pos.x,
                                bounds.bottom - bounds.top,
                                1,
                            );
                        } else {
                            SetDlgItemTextW(hwnd, LATER, w!("知道了"));
                        }
                    }
                }
                0
            }
            WM_PAINT => {
                let result = DefSubclassProc(hwnd, msg, wp, lp);
                let dc = GetDC(hwnd);
                if !dc.is_null() {
                    let mut rect = RECT::default();
                    GetClientRect(hwnd, &mut rect);
                    SetDCBrushColor(dc, 0xe4e6ed);
                    FrameRect(dc, &rect, GetStockObject(DC_BRUSH) as HBRUSH);
                    if let Some((bar, kind, deadline)) = ACTIVE.with(|slot| {
                        let state = slot.try_borrow().ok()?;
                        state
                            .as_ref()
                            .filter(|p| p.hwnd == hwnd)
                            .map(|p| (p.bar, p.kind, p.deadline))
                    }) {
                        rect.top = rect.bottom - bar;
                        FillRect(dc, &rect, GetStockObject(DC_BRUSH) as HBRUSH);
                        let fraction = deadline
                            .saturating_duration_since(Instant::now())
                            .as_secs_f32()
                            / VISIBLE_FOR.as_secs_f32();
                        rect.right = (rect.right as f32 * fraction.min(1.)).round() as i32;
                        SetDCBrushColor(dc, accent(kind));
                        FillRect(dc, &rect, GetStockObject(DC_BRUSH) as HBRUSH);
                    }
                    ReleaseDC(hwnd, dc);
                }
                result
            }
            WM_CLOSE => {
                handle_button(hwnd, CLOSE);
                0
            }
            WM_COMMAND if wp >> 16 == BN_CLICKED as usize => {
                handle_button(hwnd, (wp & 0xffff) as i32);
                0
            }
            WM_CTLCOLORSTATIC => {
                let dc = wp as HDC;
                SetTextColor(
                    dc,
                    match GetDlgCtrlID(lp as HWND) {
                        TITLE => 0x4e2537,
                        MESSAGE => 0x462d30,
                        _ => 0x755869,
                    },
                );
                SetBkColor(dc, 0xffffff);
                GetStockObject(WHITE_BRUSH) as LRESULT
            }
            WM_DRAWITEM if lp != 0 => {
                draw_button(&*(lp as *const DRAWITEMSTRUCT));
                1
            }
            _ => DefSubclassProc(hwnd, msg, wp, lp),
        }
    }
}

fn button_target() -> ::windows::core::Result<ID2D1DCRenderTarget> {
    // SAFETY: the popup owns one DC target for its lifetime on the UI thread.
    unsafe {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            // The owner-draw bounds are already in physical pixels.
            dpiX: 96.,
            dpiY: 96.,
            ..Default::default()
        })
    }
}

fn rounded_button(
    target: &ID2D1DCRenderTarget,
    item: &DRAWITEMSTRUCT,
    fill: u32,
) -> ::windows::core::Result<()> {
    let b = item.rcItem;
    let rect = ::windows::Win32::Foundation::RECT {
        left: b.left,
        top: b.top,
        right: b.right,
        bottom: b.bottom,
    };
    let width = (b.right - b.left) as f32;
    let height = (b.bottom - b.top) as f32;
    let color = |v: u32| D2D1_COLOR_F {
        r: (v & 255) as f32 / 255.,
        g: ((v >> 8) & 255) as f32 / 255.,
        b: ((v >> 16) & 255) as f32 / 255.,
        a: 1.,
    };
    // SAFETY: bind only for this WM_DRAWITEM and finish before GDI draws text.
    unsafe {
        target.BindDC(WindowsDC(item.hDC), &rect)?;
        let brush = target.CreateSolidColorBrush(&color(fill), None)?;
        target.BeginDraw();
        target.Clear(Some(&color(0xffffff)));
        target.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: 0.,
                    top: 0.,
                    right: width,
                    bottom: height,
                },
                radiusX: height / 4.,
                radiusY: height / 4.,
            },
            &brush,
        );
        target.EndDraw(None, None)
    }
}

fn draw_button(item: &DRAWITEMSTRUCT) {
    let (tone, target) = ACTIVE
        .with(|slot| {
            slot.try_borrow()
                .ok()
                .and_then(|state| state.as_ref().map(|p| (accent(p.kind), p.buttons.clone())))
        })
        .unwrap_or((0x73665d, None));
    let dc = item.hDC;
    let mut bounds = item.rcItem;
    let pressed = item.itemState & ODS_SELECTED != 0;
    // Win32 COLORREF uses BGR.
    let (fill, ink) = match item.CtlID as i32 {
        PRIMARY => (if pressed { 0x403737 } else { tone }, 0xffffff),
        LATER => (if pressed { 0xe6e8ed } else { 0xf4f5f8 }, tone),
        _ => (if pressed { 0xf4f5f8 } else { 0xffffff }, 0x625958),
    };
    // SAFETY: use only the provided paint DC and restore all selected objects.
    unsafe {
        let saved = SaveDC(dc);
        if fill == 0xffffff || !target.is_some_and(|t| rounded_button(&t, item, fill).is_ok()) {
            FillRect(dc, &bounds, GetStockObject(WHITE_BRUSH) as HBRUSH);
            if fill != 0xffffff {
                SelectObject(dc, GetStockObject(DC_BRUSH));
                SetDCBrushColor(dc, fill);
                SelectObject(dc, GetStockObject(NULL_PEN));
                let diameter = bounds.bottom / 2;
                RoundRect(dc, 0, 0, bounds.right, bounds.bottom, diameter, diameter);
            }
        }
        SelectObject(dc, SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as HFONT);
        SetTextColor(dc, ink);
        SetBkMode(dc, TRANSPARENT as i32);
        let mut label = [0u16; 64];
        let len = GetWindowTextW(item.hwndItem, label.as_mut_ptr(), label.len() as i32);
        DrawTextW(
            dc,
            label.as_ptr(),
            len,
            &mut bounds,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        if item.itemState & ODS_FOCUS != 0 {
            DrawFocusRect(dc, &bounds);
        }
        RestoreDC(dc, saved);
    }
}
