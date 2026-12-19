use super::render::Surface;
use std::{
    ptr::{null, null_mut},
    time::Instant,
};
use windows::core::{Error, Result};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Controls::WM_MOUSELEAVE,
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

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
    // SAFETY: called on the creating thread for the sole window in this process.
    unsafe {
        if msg == WM_DESTROY {
            PostQuitMessage(0);
        }
        if msg == WM_DPICHANGED {
            let rect = &*(lp as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                rect.left,
                rect.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            PostMessageW(hwnd, WM_TIMER, 1, 0);
            return 0;
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

fn paint(hwnd: HWND, surface: &mut Surface, seconds: Option<i32>, hover: bool) -> Result<()> {
    surface.draw(seconds, hover)?;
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
            return Err(Error::from_thread());
        }
    }
    Ok(())
}

pub fn run(chick: bool, seconds: Option<i32>) -> Result<()> {
    // Standalone preview: no settings, tray, reminder scheduler or WebView runtime.
    // SAFETY: all HWND, DC and message operations stay on this single UI thread.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut area = RECT::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0) == 0 {
            return Err(Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("OFFWORK · 原生悬浮窗"),
            WS_POPUP,
            (area.left + area.right) / 2,
            (area.top + area.bottom) / 2,
            1,
            1,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        if hwnd.is_null() || SetWindowSubclass(hwnd, Some(procedure), 1, 0) == 0 {
            return Err(Error::from_thread());
        }
        let mut surface = Surface::new(chick, GetDpiForWindow(hwnd))?;
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            (area.left + area.right - surface.width) / 2,
            (area.top + area.bottom - surface.height) / 2,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let start = Instant::now();
        let mut hover = false;
        let mut grip = (0, 0);
        paint(hwnd, &mut surface, seconds, hover)?;
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if seconds.is_some() && SetTimer(hwnd, 1, 1000, None) == 0 {
            return Err(Error::from_thread());
        }
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => return Err(Error::from_thread()),
                0 => break,
                _ => (),
            }
            let x = msg.lParam as i16 as i32;
            let y = (msg.lParam >> 16) as i16 as i32;
            match msg.message {
                WM_MOUSEMOVE if GetCapture() == hwnd => {
                    let mut origin = POINT::default();
                    if ClientToScreen(hwnd, &mut origin) != 0 {
                        SetWindowPos(
                            hwnd,
                            null_mut(),
                            origin.x + x - grip.0,
                            origin.y + y - grip.1,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                    continue;
                }
                WM_LBUTTONUP if GetCapture() == hwnd => {
                    ReleaseCapture();
                    hover = false;
                }
                WM_TIMER => (),
                WM_MOUSEMOVE if !hover => {
                    hover = true;
                    TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    });
                }
                WM_MOUSELEAVE => {
                    hover = false;
                }
                WM_LBUTTONDOWN => {
                    let scale = surface.dpi as i32;
                    if x >= surface.width - 17 * scale / 96 && y >= surface.height - 27 * scale / 96
                    {
                        DestroyWindow(hwnd);
                        break;
                    }
                    grip = (x, y);
                    SetCapture(hwnd);
                    continue;
                }
                WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => {
                    DestroyWindow(hwnd);
                    break;
                }
                WM_CONTEXTMENU | WM_RBUTTONUP => continue,
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
            }
            let dpi = GetDpiForWindow(hwnd);
            if dpi != surface.dpi {
                surface = Surface::new(chick, dpi)?;
            }
            let remaining = seconds.map(|s| s - start.elapsed().as_secs() as i32);
            paint(hwnd, &mut surface, remaining, hover)?;
        }
    }
    Ok(())
}
