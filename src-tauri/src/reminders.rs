use super::{
    AppState, Runtime, log_error,
    model::{Daily, clock},
    platform, position,
    reminder_lifetime::CardKind,
    timing_log,
    windows::show_reminder,
};
use std::time::{Duration, Instant};
use tauri::Manager;

pub(super) fn start(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut last_display_check = Instant::now();
        loop {
            let next = handle
                .state::<AppState>()
                .lock()
                .ok()
                .and_then(|r| r.scheduler.next);
            let wall_time = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            std::thread::sleep(poll_delay(wall_time, next));
            let app = handle.clone();
            let check_display = last_display_check.elapsed() >= Duration::from_secs(10);
            if check_display {
                last_display_check = Instant::now();
            }
            let (done, finished) = std::sync::mpsc::channel();
            if handle
                .run_on_main_thread(move || {
                    poll_reminders(&app);
                    super::windows::release_idle_settings(&app);
                    if check_display {
                        super::widget::check_display();
                    }
                    if check_display && let Some(window) = app.get_webview_window("countdown") {
                        let _ = position::recover_offscreen(&window);
                    }
                    let _ = done.send(());
                })
                .is_err()
                || finished.recv().is_err()
            {
                break;
            }
        }
    });
}

// Run the check and the actual display together on the window thread so a
// queued check observes any intervening pause, settings change or cutoff.
fn poll_reminders(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let Ok(mut runtime) = state.lock() else {
        return;
    };
    let now = clock();
    let Ok(schedule) = runtime.schedule_at(now) else {
        return;
    };
    let Runtime {
        scheduler,
        sedentary,
        path,
        waiting_for_desktop,
        settings,
        ..
    } = &mut *runtime;
    let before = Daily::from(&*scheduler);
    let mut delivery_error = None;
    scheduler.tick(&schedule, now, |due| {
        let scheduled = chrono::DateTime::from_timestamp(due, 0)
            .map(|t| t.with_timezone(&chrono::Local).format("%F %T").to_string())
            .unwrap_or_else(|| due.to_string());
        if !platform::desktop_available() {
            if *waiting_for_desktop != Some(due) {
                timing_log(
                    path,
                    format_args!("计划 {scheduled}，等待桌面解锁或恢复可用"),
                );
                *waiting_for_desktop = Some(due);
            }
            return false;
        }
        let result = show_reminder(app, settings, CardKind::offwork(schedule.start, now.second));
        if result.is_ok() {
            let gap = before
                .last_clock
                .map_or(0, |last| now.timestamp.saturating_sub(last));
            timing_log(
                path,
                format_args!("下班卡片已显示，计划 {scheduled}，距上次检查 {gap} 秒"),
            );
            *waiting_for_desktop = None;
        }
        delivery_error = result.err();
        delivery_error.is_none()
    });
    let active =
        || platform::desktop_available() && (!settings.smart_breaks || !platform::idle_for_break());
    let wrap = settings.wrap_minutes;
    if scheduler.wrap_due(&schedule, now, wrap) && platform::desktop_available() {
        let result = show_reminder(app, settings, CardKind::WrapUp { minutes: wrap });
        scheduler.wrap_shown = result.is_ok();
        delivery_error = result.err();
    }
    let was_idle = sedentary.idle;
    let had_deadline = sedentary
        .deadline(now, &schedule, settings.sedentary_minutes)
        .is_some();
    sedentary.tick(now, &schedule, settings.sedentary_minutes, active, || {
        // A wrap-up card already asks the user to stop what they are doing.
        if wrap != 0
            && scheduler.wrap_shown
            && now.second / 60 + u32::from(wrap) == u32::from(schedule.start)
        {
            return true;
        }
        delivery_error = show_reminder(app, settings, CardKind::Sedentary).err();
        delivery_error.is_none()
    });
    if was_idle != sedentary.idle
        || had_deadline
            != sedentary
                .deadline(now, &schedule, settings.sedentary_minutes)
                .is_some()
    {
        use tauri::Emitter;
        let _ = app.emit("state-changed", ());
    }
    if (
        before.date,
        before.paused,
        before.next,
        before.last_shown,
        before.last_offset,
        before.wrap_shown,
    ) != (
        scheduler.date,
        scheduler.paused,
        scheduler.next,
        scheduler.last_shown,
        scheduler.last_offset,
        scheduler.wrap_shown,
    ) && let Err(error) = runtime.persist()
    {
        runtime.warning = Some(error);
    }
    if let Some(error) = delivery_error
        && runtime.warning.as_ref() != Some(&error)
    {
        drop(runtime);
        log_error(app, error);
    }
}

fn poll_delay(wall_time: Duration, next: Option<i64>) -> Duration {
    // Keep the fallback aligned to the clock as well: a newly saved HH:MM
    // deadline can arrive while the worker is already asleep.
    let phase = Duration::new(wall_time.as_secs() % 2, wall_time.subsec_nanos());
    let heartbeat = Duration::from_secs(2) - phase;
    next.and_then(|timestamp| u64::try_from(timestamp).ok())
        .and_then(|seconds| Duration::from_secs(seconds).checked_sub(wall_time))
        .filter(|delay| !delay.is_zero())
        .map_or(heartbeat, |delay| delay.min(heartbeat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polling_wakes_at_the_scheduled_second_even_after_a_slow_previous_check() {
        let before = Duration::from_millis(59_800);
        assert_eq!(
            before + poll_delay(before, Some(60)),
            Duration::from_secs(60)
        );
        let before_repeat = Duration::from_millis(120_300);
        assert_eq!(
            before_repeat + poll_delay(before_repeat, Some(121)),
            Duration::from_secs(121)
        );
    }

    #[test]
    fn locked_or_paused_reminders_keep_a_bounded_positive_poll_delay() {
        let now = Duration::from_secs(60);
        for next in [None, Some(59), Some(60), Some(3600)] {
            assert_eq!(poll_delay(now, next), Duration::from_secs(2));
        }
        assert_eq!(
            poll_delay(Duration::from_millis(59_800), None),
            Duration::from_millis(200)
        );
    }
}
