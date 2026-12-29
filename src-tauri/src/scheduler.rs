#[derive(Clone, Debug)]
pub struct Schedule {
    pub start: u16,
    pub end: u16,
    pub interval: u16,
    pub days: [bool; 7],
}

#[cfg(test)]
impl Schedule {
    pub(crate) fn weekday_evening_fixture() -> Self {
        Self {
            start: 1080,
            end: 1260,
            interval: 10,
            days: [true, true, true, true, true, false, false],
        }
    }
}

impl Schedule {
    pub fn validate(&self) -> Result<(), String> {
        if self.start >= self.end || self.end >= 1440 {
            return Err("停止时间必须晚于下班时间，且不跨午夜".into());
        }
        if !(1..=1440).contains(&self.interval) {
            return Err("提醒间隔应为 1～1440 分钟".into());
        }
        if !self.days.iter().any(|enabled| *enabled) {
            return Err("请至少选择一个提醒日".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub date: i32,
    pub weekday: usize,
    pub second: u32,
    pub timestamp: i64,
    pub offset: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Scheduler {
    pub wrap_shown: bool,
    pub date: Option<i32>,
    pub paused: bool,
    pub next: Option<i64>,
    pub last_shown: Option<i64>,
    pub last_clock: Option<i64>,
    pub last_offset: Option<i32>,
}

impl Scheduler {
    pub fn wrap_due(&self, schedule: &Schedule, now: Clock, minutes: u16) -> bool {
        minutes != 0
            && !self.wrap_shown
            && !self.paused
            && schedule.days[now.weekday]
            && now.second / 60 + u32::from(minutes) == u32::from(schedule.start)
    }

    pub fn update_schedule(&mut self, old: &Schedule, new: &Schedule, now: Clock) -> bool {
        // days already includes today's calendar and temporary work overrides.
        if self.date == Some(now.date)
            && old.days[now.weekday] == new.days[now.weekday]
            && old.start == new.start
            && old.end == new.end
            && old.interval == new.interval
        {
            return false;
        }
        self.reconfigure();
        self.tick(new, now, |_| false);
        true
    }

    pub fn tick(
        &mut self,
        config: &Schedule,
        now: Clock,
        deliver: impl FnOnce(i64) -> bool,
    ) -> bool {
        self.roll_over(now.date);
        if self.last_offset.is_some_and(|offset| offset != now.offset)
            || self.last_clock.is_some_and(|clock| now.timestamp < clock)
        {
            self.next = None;
        }
        self.last_clock = Some(now.timestamp);
        self.last_offset = Some(now.offset);
        if self.paused || !config.days[now.weekday] || now.second >= u32::from(config.end) * 60 {
            self.next = None;
            return false;
        }
        let midnight = now.timestamp - i64::from(now.second);
        let start = midnight + i64::from(config.start) * 60;
        let end = midnight + i64::from(config.end) * 60;
        let interval = i64::from(config.interval) * 60;
        let due = self.next.unwrap_or_else(|| {
            self.last_shown
                .filter(|&last| last >= start)
                .map_or(start, |last| last.saturating_add(interval))
        });
        self.next = (due < end).then_some(due.max(start));
        let Some(next) = self.next else { return false };
        if now.timestamp < next || !deliver(next) {
            return false;
        }
        self.last_shown = Some(now.timestamp);
        let next = now.timestamp + interval;
        self.next = (next < end).then_some(next);
        true
    }
    fn roll_over(&mut self, date: i32) {
        if self.date != Some(date) {
            *self = Self {
                date: Some(date),
                ..Self::default()
            };
        }
    }
    pub fn pause(&mut self, now: Clock) {
        self.roll_over(now.date);
        self.paused = true;
        self.next = None;
    }
    pub fn resume(&mut self, config: &Schedule, now: Clock) -> bool {
        if !self.paused {
            return false;
        }
        self.paused = false;
        self.next = None;
        self.last_shown = None;
        self.tick(config, now, |_| false);
        true
    }
    pub fn snooze(&mut self, config: &Schedule, now: Clock) {
        self.tick(config, now, |_| false);
        if self.paused || !config.days[now.weekday] {
            return;
        }
        let midnight = now.timestamp - i64::from(now.second);
        let next = (now.timestamp + i64::from(config.interval) * 60)
            .max(midnight + i64::from(config.start) * 60);
        self.last_shown = Some(now.timestamp);
        self.next = (next < midnight + i64::from(config.end) * 60).then_some(next);
    }
    pub fn reconfigure(&mut self) {
        self.next = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(day: i32, weekday: usize, hour: u32, minute: u32) -> Clock {
        let second = hour * 3600 + minute * 60;
        Clock {
            date: day,
            weekday,
            second,
            timestamp: i64::from(day) * 86400 + i64::from(second),
            offset: 0,
        }
    }

    #[test]
    fn wrap_up_fires_once_in_its_minute_and_never_delays_offwork() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        let now = at(1, 0, 17, 50);
        s.tick(&c, now, |_| false);
        assert!(!s.wrap_due(&c, now, 0));
        assert!(!s.wrap_due(&c, at(1, 0, 17, 49), 10));
        assert!(!s.wrap_due(&c, at(1, 0, 17, 51), 10));
        assert!(s.wrap_due(&c, now, 10));
        s.wrap_shown = true;
        let mut restored = crate::model::Daily::from(&s).restore();
        assert!(!restored.wrap_due(&c, now, 10));
        assert!(restored.tick(&c, at(1, 0, 18, 0), |_| true));
        let tomorrow = at(2, 1, 17, 50);
        restored.tick(&c, tomorrow, |_| false);
        assert!(restored.wrap_due(&c, tomorrow, 10));
        restored.pause(tomorrow);
        assert!(!restored.wrap_due(&c, tomorrow, 10));
        let weekend = at(6, 5, 17, 50);
        restored.tick(&c, weekend, |_| false);
        assert!(!restored.wrap_due(&c, weekend, 10));
    }

    #[test]
    fn unrelated_saves_leave_the_snooze_and_poll_clock_untouched() {
        let schedule = Schedule::weekday_evening_fixture();
        let mut scheduler = Scheduler::default();
        scheduler.snooze(&schedule, at(1, 0, 18, 3));
        let mut edited = schedule.clone();
        edited.days[1] = false;
        let now = at(1, 0, 18, 5);
        assert!(!scheduler.update_schedule(&schedule, &edited, now));
        assert_eq!(scheduler.next, Some(at(1, 0, 18, 13).timestamp));
        assert_eq!(scheduler.last_clock, Some(at(1, 0, 18, 3).timestamp));
        edited.interval = 15;
        assert!(scheduler.update_schedule(&schedule, &edited, now));
        assert_eq!(scheduler.next, Some(at(1, 0, 18, 18).timestamp));
        edited.days[0] = false;
        assert!(scheduler.update_schedule(&schedule, &edited, now));
        assert_eq!(scheduler.next, None);
    }

    #[test]
    fn pause_before_first_poll_of_new_day_does_not_keep_yesterdays_wrap() {
        let config = Schedule::weekday_evening_fixture();
        let mut scheduler = Scheduler::default();
        scheduler.tick(&config, at(1, 0, 18, 0), |_| true);
        scheduler.wrap_shown = true;
        scheduler.pause(at(2, 1, 0, 0));
        assert!(scheduler.resume(&config, at(2, 1, 9, 0)));
        assert!(scheduler.wrap_due(&config, at(2, 1, 17, 50), 10));
    }

    #[test]
    fn saving_at_midnight_rolls_over_even_without_setting_changes() {
        let schedule = Schedule::weekday_evening_fixture();
        let mut scheduler = Scheduler::default();
        scheduler.pause(at(1, 0, 20, 0));
        assert!(scheduler.update_schedule(&schedule, &schedule, at(2, 1, 0, 0)));
        assert!(!scheduler.paused);
        assert_eq!(scheduler.next, Some(at(2, 1, 18, 0).timestamp));
    }

    #[test]
    fn default_schedule_stops_at_2300_and_starts_fresh_next_day() {
        let config = crate::model::Settings::default().schedule().unwrap();
        let mut scheduler = Scheduler::default();
        assert!(!scheduler.tick(&config, at(1, 0, 18, 29), |_| true));
        assert!(scheduler.tick(&config, at(1, 0, 18, 30), |_| true));
        assert!(scheduler.tick(&config, at(1, 0, 22, 50), |_| true));
        assert_eq!(scheduler.next, None);
        assert!(!Scheduler::default().tick(&config, at(1, 0, 23, 0), |_| true));
        assert!(!scheduler.tick(&config, at(2, 1, 0, 0), |_| true));
        assert_eq!(scheduler.next, Some(at(2, 1, 18, 30).timestamp));
    }

    #[test]
    fn failed_delivery_retries_on_the_next_check() {
        let mut scheduler = Scheduler::default();
        let config = Schedule::weekday_evening_fixture();
        assert!(!scheduler.tick(&config, at(1, 0, 18, 0), |_| false));
        assert!(scheduler.tick(&config, at(1, 0, 18, 1), |_| true));
        assert_eq!(scheduler.next, Some(at(1, 0, 18, 11).timestamp));
        scheduler.tick(&config, at(1, 0, 18, 2), |_| {
            panic!("attempted early delivery")
        });
    }
    #[test]
    fn unavailable_at_1830_keeps_original_deadline_until_1843() {
        let config = Schedule {
            start: 18 * 60 + 30,
            ..Schedule::weekday_evening_fixture()
        };
        let mut scheduler = Scheduler::default();
        let due = at(1, 0, 18, 30);
        let available = at(1, 0, 18, 43);
        assert!(!scheduler.tick(&config, due, |_| false));
        assert!(scheduler.tick(&config, available, |scheduled| scheduled == due.timestamp));
        assert_eq!(scheduler.next, Some(at(1, 0, 18, 53).timestamp));
    }

    #[test]
    fn first_reminder_fires_at_start_and_not_twice() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        assert!(!s.tick(&c, at(1, 0, 17, 59), |_| true));
        assert!(s.tick(&c, at(1, 0, 18, 0), |_| true));
        assert!(!s.tick(&c, at(1, 0, 18, 0), |_| true));
    }
    #[test]
    fn repeats_only_after_the_interval() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        assert!(s.tick(&c, at(1, 0, 18, 0), |_| true));
        assert!(!s.tick(&c, at(1, 0, 18, 9), |_| true));
        assert!(s.tick(&c, at(1, 0, 18, 10), |_| true));
    }
    #[test]
    fn missed_reminders_merge_into_one_after_resume() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        s.tick(&c, at(1, 0, 18, 0), |_| true);
        assert!(!s.tick(&c, at(1, 0, 18, 30), |_| false));
        assert!(s.tick(&c, at(1, 0, 18, 35), |_| true));
        assert_eq!(s.next, Some(153900)); // day 1, 18:45
        assert!(!s.tick(&c, at(1, 0, 18, 35), |_| true));
    }
    #[test]
    fn pause_survives_same_day_but_resets_next_day() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        s.pause(at(1, 0, 17, 0));
        assert!(!s.tick(&c, at(1, 0, 18, 0), |_| true));
        assert!(s.tick(&c, at(2, 1, 18, 0), |_| true));
    }
    #[test]
    fn no_reminder_on_weekends_or_at_cutoff() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        assert!(!s.tick(&c, at(1, 5, 18, 0), |_| true));
        assert_eq!(s.next, None);
        assert!(!s.tick(&c, at(2, 1, 21, 0), |_| true));
        assert_eq!(s.next, None);
    }
    #[test]
    fn snooze_moves_next_reminder_and_respects_cutoff() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        s.tick(&c, at(1, 0, 18, 0), |_| true);
        s.snooze(&c, at(1, 0, 18, 5));
        assert!(!s.tick(&c, at(1, 0, 18, 10), |_| true));
        assert!(s.tick(&c, at(1, 0, 18, 15), |_| true));
        s.snooze(&c, at(1, 0, 20, 55));
        assert_eq!(s.next, None);
    }
    #[test]
    fn resume_clears_pause_and_reminds_when_due() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        s.pause(at(1, 0, 18, 0));
        s.resume(&c, at(1, 0, 18, 5));
        assert!(s.tick(&c, at(1, 0, 18, 5), |_| true));
    }
    #[test]
    fn moving_clock_back_does_not_repeat_previous_reminder() {
        let c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        s.tick(&c, at(1, 0, 18, 10), |_| true);
        assert!(!s.tick(&c, at(1, 0, 18, 0), |_| true));
        assert!(!s.tick(&c, at(1, 0, 18, 10), |_| true));
        assert!(s.tick(&c, at(1, 0, 18, 20), |_| true));
    }
    #[test]
    fn reconfigure_applies_new_start_time_without_repeating() {
        let mut c = Schedule::weekday_evening_fixture();
        let mut s = Scheduler::default();
        s.tick(&c, at(1, 0, 17, 0), |_| true);
        c.start = 1020;
        s.reconfigure();
        assert!(s.tick(&c, at(1, 0, 17, 0), |_| true));
        s.reconfigure();
        assert!(!s.tick(&c, at(1, 0, 17, 0), |_| true));
    }
    #[test]
    fn moving_offwork_later_honors_the_new_first_reminder() {
        let mut config = Schedule::weekday_evening_fixture();
        let mut scheduler = Scheduler::default();
        assert!(scheduler.tick(&config, at(1, 0, 18, 0), |_| true));
        config.start = 18 * 60 + 5;
        scheduler.reconfigure();
        assert!(!scheduler.tick(&config, at(1, 0, 18, 1), |_| true));
        assert!(scheduler.tick(&config, at(1, 0, 18, 5), |_| true));
        assert!(!scheduler.tick(&config, at(1, 0, 18, 5), |_| true));
    }

    #[test]
    fn redundant_resume_preserves_a_snoozed_reminder() {
        let config = Schedule::weekday_evening_fixture();
        let mut scheduler = Scheduler::default();
        scheduler.snooze(&config, at(1, 0, 18, 1));
        scheduler.resume(&config, at(1, 0, 18, 2));
        assert!(!scheduler.tick(&config, at(1, 0, 18, 2), |_| true));
        assert!(scheduler.tick(&config, at(1, 0, 18, 11), |_| true));
    }

    #[test]
    fn invalid_intervals_times_and_empty_days_are_rejected() {
        let mut c = Schedule {
            interval: 0,
            ..Schedule::weekday_evening_fixture()
        };
        assert!(c.validate().is_err());
        c.interval = 1441;
        assert!(c.validate().is_err());
        c.interval = 10;
        c.end = c.start;
        assert!(c.validate().is_err());
        c.end = 1440;
        assert!(c.validate().is_err());
        c.end = 1260;
        c.days = [false; 7];
        assert!(c.validate().is_err());
    }
}
