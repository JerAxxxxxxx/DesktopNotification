fn idle_elapsed(now: u32, last: u32) -> bool {
    (300_000..=i32::MAX as u32).contains(&now.wrapping_sub(last))
}

#[test]
fn five_minute_idle_boundary_handles_tick_rollover() {
    assert!(!idle_elapsed(300_000, 1));
    assert!(idle_elapsed(300_001, 1));
    assert!(idle_elapsed(299_999, u32::MAX));
    assert!(!idle_elapsed(1, 2));
}

pub fn idle_for_break() -> bool {
    use windows_sys::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: the OS only writes the last input timestamp to this stack value.
    unsafe { GetLastInputInfo(&mut last) != 0 && idle_elapsed(GetTickCount(), last.dwTime) }
}

fn needs_repair(command: &str, current: &str) -> bool {
    let Some(old) = command.trim().strip_suffix(" --autostart") else {
        return false;
    };
    let old = old.trim_matches('"');
    let known = |path: &str| {
        let path = std::path::Path::new(path);
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        path.is_absolute()
            && (name == "offwork.exe"
                || name
                    .strip_prefix("offwork-")
                    .and_then(|v| v.strip_suffix("-x64-portable.exe"))
                    .is_some_and(|v| {
                        v.split('.').count() == 3 && v.split('.').all(|n| n.parse::<u32>().is_ok())
                    }))
    };
    !old.eq_ignore_ascii_case(current) && known(old) && known(current)
}

// Only correct a previously enabled per-user entry. Never change StartupApproved.
pub fn repair_autostart(name: &str) -> Result<(), String> {
    use windows_registry::CURRENT_USER;
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let path = std::env::current_exe().map_err(|e| e.to_string())?;
    let Some(path) = path.to_str() else {
        return Ok(());
    };
    let Ok(old) = CURRENT_USER.open(RUN).and_then(|key| key.get_string(name)) else {
        return Ok(());
    };
    if needs_repair(&old, path) {
        CURRENT_USER
            .options()
            .write()
            .open(RUN)
            .and_then(|key| key.set_string(name, format!(r#""{path}" --autostart"#)))
            .map_err(|e| format!("无法更新登录启动路径：{e}"))?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
#[test]
fn only_retarget_an_existing_offwork_login_command() {
    let new = r"C:\My Apps\Offwork-0.7.0-x64-portable.exe";
    assert!(needs_repair(
        r#""C:\Old Apps\Offwork-0.6.27-x64-portable.exe" --autostart"#,
        new
    ));
    assert!(!needs_repair(
        r#"C:\My Apps\Offwork-0.7.0-x64-portable.exe --autostart"#,
        new
    ));
    assert!(!needs_repair(r#"C:\other.exe --autostart"#, new));
    assert!(!needs_repair(r#"C:\offwork.exe --extra --autostart"#, new));
    assert!(!needs_repair(
        r#"C:\offwork.exe --autostart"#,
        r"C:\test\recovery.exe"
    ));
}

#[cfg(target_os = "windows")]
pub fn desktop_available() -> bool {
    // Only inspect the input desktop; never switch or activate desktops.
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> isize;
        fn GetUserObjectInformationW(
            handle: isize,
            index: i32,
            info: *mut u16,
            length: u32,
            needed: *mut u32,
        ) -> i32;
        fn CloseDesktop(handle: isize) -> i32;
    }
    unsafe {
        let desktop = OpenInputDesktop(0, 0, 1);
        if desktop == 0 {
            return false;
        }
        let mut name = [0u16; 256];
        let mut needed = 0;
        let ok = GetUserObjectInformationW(desktop, 2, name.as_mut_ptr(), 512, &mut needed);
        CloseDesktop(desktop);
        ok != 0
            && String::from_utf16_lossy(
                &name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())],
            )
            .eq_ignore_ascii_case("default")
    }
}
#[cfg(not(target_os = "windows"))]
pub fn desktop_available() -> bool {
    true
}

pub fn double_click_ms() -> u32 {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDoubleClickTime() -> u32;
        }
        unsafe { GetDoubleClickTime() }
    }
    #[cfg(not(target_os = "windows"))]
    {
        500
    }
}

pub fn play_sound() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn PlaySoundW(sound: *const u16, module: isize, flags: u32) -> i32;
        }
        let alias: Vec<u16> = "SystemNotification".encode_utf16().chain(Some(0)).collect();
        unsafe {
            PlaySoundW(alias.as_ptr(), 0, 0x00010000 | 0x0001 | 0x0002);
        }
    }
}
