mod commands;
mod court;
mod dashboard;
mod extras;
mod model;
mod native_reminder;
mod platform;
mod position;
mod reminder_lifetime;
mod reminders;
mod scheduler;
mod sedentary;
mod storage;
mod widget;
#[cfg(feature = "native-preview")]
pub use widget::render as preview_render;
mod windows;
mod work_calendar;

use commands::{change_reminder, test_reminder};
use model::{CountdownAppearance, Daily, Saved, Settings, Snapshot, clock};
use reminder_lifetime::ReminderLifetime;
use scheduler::Scheduler;
use sedentary::SedentaryTimer;
use std::{path::PathBuf, sync::Mutex};
use tauri::{
    Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;
use windows::{change_countdown_visibility, show_settings};

struct Runtime {
    settings: Settings,
    countdown_visible: bool,
    countdown_appearance: CountdownAppearance,
    countdown_position: Option<position::Placement>,
    temporary_work_date: Option<chrono::NaiveDate>,
    scheduler: Scheduler,
    sedentary: SedentaryTimer,
    waiting_for_desktop: Option<i64>,
    warning: Option<String>,
    path: PathBuf,
}

impl Runtime {
    fn persist(&mut self) -> Result<(), String> {
        let saved = Saved {
            settings: self.settings.clone(),
            daily: Daily::from(&self.scheduler),
            countdown_position: self.countdown_position.clone(),
            temporary_work_date: self.temporary_work_date,
            countdown_visible: self.countdown_visible,
            countdown_appearance: self.countdown_appearance,
        };
        let data = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
        storage::save(&self.path, &data).map_err(|e| format!("无法保存设置：{e}"))
    }
    fn schedule_at(&self, now: scheduler::Clock) -> Result<scheduler::Schedule, String> {
        self.schedule_for(&self.settings, now)
    }

    fn schedule_for(
        &self,
        settings: &Settings,
        now: scheduler::Clock,
    ) -> Result<scheduler::Schedule, String> {
        let mut schedule = settings.schedule()?;
        if let Some(date) = chrono::NaiveDate::from_num_days_from_ce_opt(now.date) {
            schedule.days[now.weekday] = self.temporary_work_date == Some(date)
                || work_calendar::is_workday(settings, date, now.weekday);
        }
        Ok(schedule)
    }
    fn snapshot(&self) -> Snapshot {
        let now = clock();
        self.snapshot_at(now, &self.schedule_at(now).expect("validated settings"))
    }

    fn snapshot_at(&self, now: scheduler::Clock, schedule: &scheduler::Schedule) -> Snapshot {
        // The window can be activated before the first poll after midnight.
        // Project today's schedule without consuming a due reminder or saving it.
        let mut today;
        let scheduler = if self.scheduler.date == Some(now.date) {
            &self.scheduler
        } else {
            today = Scheduler::default();
            today.tick(schedule, now, |_| false);
            &today
        };
        let phase = if scheduler.paused {
            "paused"
        } else if !schedule.days[now.weekday] {
            "dayOff"
        } else if scheduler.next.is_none() || now.second >= u32::from(schedule.end) * 60 {
            "finished"
        } else if scheduler.next.is_some_and(|n| n <= now.timestamp) {
            "due"
        } else {
            "scheduled"
        };
        Snapshot {
            sedentary_at: self
                .sedentary
                .deadline(now, schedule, self.settings.sedentary_minutes),
            sedentary_idle: self.sedentary.idle
                && SedentaryTimer::enabled_at(now, schedule, self.settings.sedentary_minutes),
            sedentary_snoozed: self.sedentary.snoozed,
            double_click_ms: platform::double_click_ms(),
            temporary_work_date: self.temporary_work_date,
            settings: self.settings.clone(),
            countdown_visible: self.countdown_visible,
            countdown_appearance: self.countdown_appearance,
            paused: scheduler.paused,
            phase: phase.into(),
            next_at: scheduler.next,
            warning: self.warning.clone(),
            config_path: self.path.display().to_string(),
        }
    }
}

type AppState = Mutex<Runtime>;

fn timing_log(settings_path: &std::path::Path, message: std::fmt::Arguments<'_>) {
    use std::io::Write;
    let path = settings_path.with_file_name("reminder-timing.log");
    let full = path.metadata().is_ok_and(|m| m.len() >= 128 * 1024);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(full)
        .append(!full)
        .open(path)
    {
        let _ = writeln!(
            file,
            "{} {message}",
            chrono::Local::now().format("%F %T%.3f")
        );
    }
}

fn log_error(app: &tauri::AppHandle, message: String) {
    if let Some(state) = app.try_state::<AppState>()
        && let Ok(mut runtime) = state.lock()
    {
        runtime.warning = Some(message.clone());
    }
    if let Ok(directory) = app.path().app_data_dir() {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(directory.join("offwork.log"))
        {
            let _ = writeln!(file, "{} {message}", chrono::Local::now().to_rfc3339());
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_settings(app)
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--autostart"])
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            extras::import_preferences,
            commands::get_snapshot,
            commands::save_settings,
            windows::set_countdown_visibility,
            windows::end_challenge,
            windows::set_countdown_appearance,
            windows::move_countdown,
            windows::countdown_peek_side,
            commands::reminder_action,
            commands::test_reminder,
            commands::open_settings,
            windows::get_settings_draft,
            windows::set_settings_draft
        ])
        .setup(|app| {
            let path = app.path().app_data_dir()?.join("settings.json");
            let (saved, warning) = storage::load_settings(&path)?;
            let mut runtime = Runtime {
                scheduler: saved.daily.restore(),
                sedentary: SedentaryTimer::default(),
                settings: saved.settings,
                countdown_visible: saved.countdown_visible,
                countdown_appearance: saved.countdown_appearance,
                countdown_position: saved.countdown_position,
                temporary_work_date: saved.temporary_work_date,
                path,
                waiting_for_desktop: None,
                warning,
            };
            match app.autolaunch().is_enabled() {
                Ok(enabled) => {
                    if enabled
                        && runtime.settings.autostart
                        && !cfg!(debug_assertions)
                        && app.config().identifier == "com.hugo.offwork"
                        && let Err(error) = platform::repair_autostart(&app.package_info().name)
                    {
                        runtime.warning = Some(error);
                    }
                    runtime.settings.autostart = enabled;
                }
                Err(error) => runtime.warning = Some(format!("无法读取自动启动状态：{error}")),
            }
            let now = clock();
            let schedule = runtime.schedule_at(now)?;
            runtime.scheduler.tick(&schedule, now, |_| false);
            // The schedule is already loaded. A temporarily read-only config
            // directory should not stop the tray or today's reminders.
            if let Err(error) = runtime.persist() {
                runtime.warning = Some(match runtime.warning.take() {
                    Some(warning) => format!("{warning}；{error}"),
                    None => error,
                });
            }
            timing_log(
                &runtime.path,
                format_args!("程序启动，下班时间 {}", runtime.settings.start_time),
            );
            app.manage(extras::Store::default());
            app.manage(Mutex::new(runtime));
            app.manage(Mutex::new(ReminderLifetime::default()));
            app.manage(Mutex::new(windows::SettingsState::default()));

            let open = MenuItem::with_id(app, "open", "打开设置", true, None::<&str>)?;
            let toggle = MenuItem::with_id(
                app,
                "countdown",
                "显示 / 隐藏下班倒计时",
                true,
                None::<&str>,
            )?;
            let test = MenuItem::with_id(app, "test", "测试提醒", true, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "暂停今日下班提醒", true, None::<&str>)?;
            let resume = MenuItem::with_id(app, "resume", "恢复下班提醒", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出下班啦", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &toggle, &test, &pause, &resume, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().expect("bundled icon").clone())
                .tooltip("OFFWORK")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_settings(app),
                    "countdown" => {
                        if let Err(error) = change_countdown_visibility(app, None) {
                            log_error(app, error);
                        }
                    }
                    "test" => {
                        if let Err(error) = test_reminder(app.clone(), app.state()) {
                            log_error(app, error);
                        }
                    }
                    "pause" | "resume" => {
                        if let Err(e) = change_reminder(app, event.id.as_ref()) {
                            log_error(app, e);
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show_settings(tray.app_handle());
                    }
                })
                .build(app)?;
            reminders::start(app.handle().clone());
            windows::restore_countdown(app.handle(), true);
            if !std::env::args().any(|arg| arg == "--autostart") {
                show_settings(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if window.label() == "countdown" {
                    if let Err(error) =
                        change_countdown_visibility(window.app_handle(), Some(false))
                    {
                        log_error(window.app_handle(), error);
                    }
                } else if let Some(main) = window.get_webview_window("main") {
                    windows::close_settings(&main);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("无法启动下班啦")
        .run(|_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                dashboard::shutdown();
                widget::hide();
            }
            // Destroying the last WebView must not stop the tray or the scheduler.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_day_reloads_and_only_affects_its_local_date() {
        use chrono::{Datelike, NaiveDate};
        let chosen: NaiveDate = "2027-05-03".parse().unwrap();
        let settings = Settings {
            follow_holiday_calendar: true,
            ..Settings::default()
        };
        let mut runtime = Runtime {
            settings,
            scheduler: Scheduler::default(),
            sedentary: SedentaryTimer::default(),
            countdown_visible: true,
            countdown_appearance: CountdownAppearance::default(),
            countdown_position: None,
            temporary_work_date: Some(chosen),
            waiting_for_desktop: None,
            warning: None,
            path: std::env::temp_dir().join(format!("offwork-day-{}.json", std::process::id())),
        };
        runtime.persist().unwrap();
        let (saved, _) = storage::load_settings(&runtime.path).unwrap();
        std::fs::remove_file(&runtime.path).unwrap();
        runtime.temporary_work_date = saved.temporary_work_date;
        runtime.settings = saved.settings;
        for (date, workday) in [
            ("2027-05-03", true),
            ("2027-05-04", false),
            ("2027-05-08", true),
        ] {
            let date: NaiveDate = date.parse().unwrap();
            let weekday = date.weekday().num_days_from_monday() as usize;
            let now = scheduler::Clock {
                date: date.num_days_from_ce(),
                weekday,
                second: 0,
                timestamp: 0,
                offset: 0,
            };
            assert_eq!(runtime.schedule_at(now).unwrap().days[weekday], workday);
        }
    }

    #[test]
    fn last_reminder_of_the_day_finishes_the_schedule() {
        let mut runtime = Runtime {
            settings: Settings {
                start_time: "00:00".into(),
                end_time: "23:59".into(),
                interval_minutes: 1440,
                days: [true; 7],
                ..Settings::default()
            },
            scheduler: Scheduler::default(),
            sedentary: SedentaryTimer::default(),
            countdown_visible: true,
            countdown_appearance: CountdownAppearance::default(),
            countdown_position: None,
            temporary_work_date: None,
            waiting_for_desktop: None,
            warning: None,
            path: PathBuf::new(),
        };
        let midnight = scheduler::Clock {
            date: 1,
            weekday: 0,
            second: 0,
            timestamp: 86400,
            offset: 0,
        };
        let schedule = runtime.schedule_at(midnight).unwrap();
        assert!(runtime.scheduler.tick(&schedule, midnight, |_| true));
        assert_eq!(runtime.snapshot_at(midnight, &schedule).phase, "finished");
    }

    fn test_runtime() -> Runtime {
        Runtime {
            settings: Settings::default(),
            scheduler: Scheduler::default(),
            sedentary: SedentaryTimer::default(),
            countdown_visible: true,
            countdown_appearance: CountdownAppearance::default(),
            countdown_position: None,
            temporary_work_date: None,
            waiting_for_desktop: None,
            warning: None,
            path: PathBuf::new(),
        }
    }

    #[test]
    fn snapshot_after_midnight_does_not_show_yesterdays_pause_even_before_poll() {
        let mut runtime = test_runtime();
        let now = scheduler::Clock {
            date: 2,
            weekday: 1,
            second: 0,
            timestamp: 172800,
            offset: 0,
        };
        runtime.scheduler.pause(scheduler::Clock {
            date: 1,
            weekday: 0,
            timestamp: 172799,
            second: 86399,
            ..now
        });
        let snap = runtime.snapshot_at(now, &runtime.settings.schedule().unwrap());
        assert!(!snap.paused);
        assert_eq!(snap.phase, "scheduled");
        assert_eq!(snap.next_at, Some(239400));
        assert_eq!(runtime.scheduler.date, Some(1));
    }

    #[test]
    fn stale_idle_indicator_clears_as_soon_as_today_is_disabled() {
        let mut runtime = test_runtime();
        let now = scheduler::Clock {
            date: 1,
            weekday: 0,
            second: 600,
            timestamp: 600,
            offset: 0,
        };
        let mut schedule = runtime.settings.schedule().unwrap();
        runtime.sedentary.idle = true;
        assert!(runtime.snapshot_at(now, &schedule).sedentary_idle);
        schedule.days[0] = false;
        assert!(!runtime.snapshot_at(now, &schedule).sedentary_idle);
    }
}
