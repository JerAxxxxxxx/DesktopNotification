#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod desktop;
use offwork_lib::preview_render as render;
use render::Surface;
use std::cell::RefCell;
use tauri::{WebviewUrl, WebviewWindowBuilder};

thread_local! {
    static SURFACES: RefCell<Option<[Surface; 2]>> = const { RefCell::new(None) };
}

#[tauri::command]
fn frames(seconds: Option<i32>, dpi: u32) -> Result<tauri::ipc::Response, String> {
    if !(96..=480).contains(&dpi) {
        return Err("缩放范围应为 100% ～ 500%".into());
    }
    SURFACES
        .with(|cache| -> windows::core::Result<_> {
            let mut cache = cache.borrow_mut();
            if cache.as_ref().is_none_or(|pair| pair[0].dpi != dpi) {
                *cache = Some([Surface::new(false, dpi)?, Surface::new(true, dpi)?]);
            }
            let mut data = Vec::new();
            for surface in cache.as_mut().unwrap() {
                surface.draw(seconds, false)?;
                // Canvas takes straight RGBA, layered windows take premultiplied BGRA.
                data.reserve(surface.pixels().len());
                for p in surface.pixels().as_chunks::<4>().0 {
                    let a = u32::from(p[3]);
                    let channel = |v: u8| ((u32::from(v) * 255 + a / 2) / a.max(1)).min(255) as u8;
                    data.extend([channel(p[2]), channel(p[1]), channel(p[0]), p[3]]);
                }
            }
            Ok(tauri::ipc::Response::new(data))
        })
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn launch(app: tauri::AppHandle, chick: bool, seconds: Option<i32>) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe)
        .arg(if chick { "--chick" } else { "--classic" })
        .arg(seconds.map_or("off".to_owned(), |s| s.to_string()))
        .spawn()
        .map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next();
    if matches!(mode.as_deref(), Some("--classic" | "--chick")) {
        let seconds = match args.next().as_deref() {
            Some("off") => None,
            Some(s) => s.parse::<i32>().ok().filter(|n| n.unsigned_abs() <= 86400),
            None => Some(7548),
        };
        if let Err(err) = desktop::run(mode.as_deref() == Some("--chick"), seconds) {
            let msg: Vec<u16> = format!("原生悬浮窗启动失败：{err}\0")
                .encode_utf16()
                .collect();
            // SAFETY: both UTF-16 strings remain valid during this call.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    std::ptr::null_mut(),
                    msg.as_ptr(),
                    windows_sys::core::w!("OFFWORK"),
                    16,
                );
            }
        }
        return;
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![frames, launch])
        .setup(move |app| {
            let single = match mode.as_deref() {
                Some("--web-classic") => Some("classic"),
                Some("--web-chick") => Some("chick"),
                _ => None,
            };
            let page = single.map_or_else(
                || "index.html".into(),
                |skin| format!("index.html?skin={skin}"),
            );
            let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(page.into()))
                .center()
                .resizable(false)
                .title("OFFWORK · 悬浮窗对比");
            if let Some(skin) = single {
                let height = if skin == "classic" { 27. } else { 82. };
                let window = builder
                    .inner_size(102., height)
                    .min_inner_size(102., 27.)
                    .transparent(true)
                    .decorations(false)
                    .shadow(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .focused(false)
                    .background_color(tauri::window::Color(0, 0, 0, 0))
                    .build()?;
                window.set_size(tauri::LogicalSize::new(102., height))?;
            } else {
                builder.inner_size(518., 482.).maximizable(false).build()?;
            }
            Ok(())
        })
        .build(tauri::generate_context!(
            "examples/native_preview/tauri.conf.json"
        ))
        .expect("无法打开悬浮窗对比")
        .run(|_, event| {
            // Release Direct2D objects on the owning UI thread before DLL teardown.
            if matches!(event, tauri::RunEvent::Exit) {
                SURFACES.with(|cache| drop(cache.take()));
            }
        });
}

#[cfg(test)]
fn render(seconds: Option<i32>, chick: bool, dpi: u32) -> Vec<u8> {
    let mut surface = render::Surface::new(chick, dpi).unwrap();
    surface.draw(seconds, false).unwrap();
    surface.pixels().to_vec()
}

#[test]
fn chick_only_adds_art_above_the_same_clock_on_a_transparent_surface() {
    for (dpi, width, short, tall) in [(96, 102, 27, 82), (120, 128, 34, 103), (144, 153, 41, 123)] {
        let clock = render(Some(3601), false, dpi);
        let pet = render(Some(3601), true, dpi);
        assert_eq!(clock.len(), width * short * 4);
        assert_eq!(pet.len(), width * tall * 4);
        assert_eq!(pet[3], 0);
        assert!(
            pet[..width * 55 * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] > 200)
        );
        let indicator = |image: &[u8]| {
            image
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| **px == [148, 142, 131, 255])
                .count()
        };
        assert!(indicator(&clock) > 10 && indicator(&pet) > 10);
    }
}
