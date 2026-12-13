use super::{
    AppState,
    model::{Settings, Snapshot, clock},
    reminder_lifetime::{CardKind, ReminderCard, ReminderLifetime},
    sedentary::SedentaryTimer,
    timing_log,
    windows::{hide_reminder, hide_reminder_if, show_reminder, show_settings},
};
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub(super) fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
    let runtime = state.lock().map_err(|e| e.to_string())?;
    Ok(runtime.snapshot())
}

// An enabled portable EXE may have moved. Refresh its path on save, but
// a Windows policy that blocks this refresh need not block reminder edits.
fn autostart_for_save(
    previous: bool,
    requested: bool,
    apply: impl FnOnce() -> Result<bool, String>,
) -> Result<(Option<bool>, Option<String>), String> {
    if !previous && !requested {
        return Ok((None, None));
    }
    match apply() {
        Ok(old) => Ok((Some(old), None)),
        Err(error) if previous == requested => Ok((None, Some(error))),
        Err(error) => Err(error),
    }
}

#[tauri::command]
pub(super) fn save_settings(
    app: tauri::AppHandle,
    settings: Settings,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut runtime = state.lock().map_err(|e| e.to_string())?;
    let now = clock();
    let schedule = runtime.schedule_for(&settings, now)?;
    let previous_schedule = runtime.schedule_at(now)?;
    let previous_settings = runtime.settings.clone();
    let previous_scheduler = runtime.scheduler.clone();
    let (rollback_autostart, warning) =
        autostart_for_save(previous_settings.autostart, settings.autostart, || {
            let manager = app.autolaunch();
            let old = manager
                .is_enabled()
                .map_err(|e| format!("无法读取自动启动状态：{e}"))?;
            if settings.autostart {
                manager.enable()
            } else {
                manager.disable()
            }
            .map_err(|e| format!("无法修改自动启动：{e}"))?;
            Ok(old)
        })?;
    runtime.settings = settings;
    let changed = runtime
        .scheduler
        .update_schedule(&previous_schedule, &schedule, now);
    if let Err(error) = runtime.persist() {
        runtime.settings = previous_settings;
        runtime.scheduler = previous_scheduler;
        let Some(previous_autostart) = rollback_autostart else {
            return Err(error);
        };
        let rollback = if previous_autostart {
            app.autolaunch().enable()
        } else {
            app.autolaunch().disable()
        };
        return Err(match rollback {
            Ok(_) => error,
            Err(e) => format!("{error}；自动启动恢复失败：{e}"),
        });
    }
    timing_log(
        &runtime.path,
        format_args!("设置已保存，下班时间 {}", runtime.settings.start_time),
    );
    runtime.warning = warning;
    let snapshot = runtime.snapshot_at(now, &schedule);
    drop(runtime);
    let sedentary_enabled =
        SedentaryTimer::enabled_at(now, &schedule, snapshot.settings.sedentary_minutes);
    hide_reminder_if(&app, |lifetime| {
        lifetime.invalidated_by_save(changed, sedentary_enabled)
    });
    app.emit("state-changed", ()).map_err(|e| e.to_string())?;
    Ok(snapshot)
}

pub(super) fn change_reminder(app: &tauri::AppHandle, action: &str) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut runtime = state.lock().map_err(|e| e.to_string())?;
    let now = clock();
    let schedule = runtime.schedule_at(now)?;
    let previous = runtime.scheduler.clone();
    let old_date = runtime.temporary_work_date;
    match action {
        "pause" => runtime.scheduler.pause(now),
        "resume" => {
            if !runtime.scheduler.resume(&schedule, now) {
                return Ok(runtime.snapshot());
            }
        }
        "work_today" | "cancel_work_today" => {
            let date = chrono::NaiveDate::from_num_days_from_ce_opt(now.date).ok_or("日期无效")?;
            runtime.temporary_work_date = (action == "work_today").then_some(date);
            runtime.scheduler.reconfigure();
            if action == "work_today" {
                runtime.scheduler.paused = false;
            }
            let updated = runtime.schedule_at(now)?;
            runtime.scheduler.tick(&updated, now, |_| false);
        }
        "snooze" => runtime.scheduler.snooze(&schedule, now),
        _ => return Err("未知操作".into()),
    }
    if let Err(error) = runtime.persist() {
        runtime.scheduler = previous;
        runtime.temporary_work_date = old_date;
        return Err(error);
    }
    timing_log(&runtime.path, format_args!("提醒操作 {action}"));
    let snapshot = runtime.snapshot();
    drop(runtime);
    hide_reminder(app);
    app.emit("state-changed", ()).map_err(|e| e.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(super) fn reminder_action(app: tauri::AppHandle, action: String) -> Result<Snapshot, String> {
    change_reminder(&app, &action)
}

#[tauri::command]
pub(super) fn test_reminder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let settings = state.lock().map_err(|e| e.to_string())?.settings.clone();
    show_reminder(&app, &settings, CardKind::Preview)
}

#[tauri::command]
pub(super) fn open_settings(app: tauri::AppHandle) {
    show_settings(&app);
}

#[tauri::command]
pub(super) fn get_reminder_card(
    state: State<'_, Mutex<ReminderLifetime>>,
) -> Result<Option<ReminderCard>, String> {
    Ok(state.lock().map_err(|e| e.to_string())?.card().cloned())
}

#[tauri::command]
pub(super) fn card_action(app: tauri::AppHandle, id: u32, action: String) -> Result<(), String> {
    let state = app.state::<Mutex<ReminderLifetime>>();
    if action == "snoozeSedentary" {
        let runtime = app.state::<AppState>();
        let mut runtime = runtime.lock().map_err(|e| e.to_string())?;
        let current = state
            .lock()
            .map_err(|e| e.to_string())?
            .card()
            .is_some_and(|card| card.id == id && card.kind == CardKind::Sedentary);
        if current {
            runtime.sedentary.snooze(clock());
            hide_reminder(&app);
        }
        return Ok(());
    }
    let action = state.lock().map_err(|e| e.to_string())?.action(id, &action);
    match action {
        None => Ok(()),
        Some("dismiss") => {
            hide_reminder(&app);
            Ok(())
        }
        Some(action) => change_reminder(&app, action).map(|_| ()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_saves_work_with_restricted_autostart_permissions() {
        let denied = || Err("启动项受限".to_owned());
        assert_eq!(
            autostart_for_save(false, false, || panic!("unexpected registry access")).unwrap(),
            (None, None)
        );
        assert_eq!(
            autostart_for_save(true, true, denied).unwrap(),
            (None, Some("启动项受限".to_owned()))
        );
        assert!(autostart_for_save(false, true, denied).is_err());
        assert!(autostart_for_save(true, false, denied).is_err());
        assert_eq!(
            autostart_for_save(false, true, || Ok(false)).unwrap().0,
            Some(false)
        );
    }
}
