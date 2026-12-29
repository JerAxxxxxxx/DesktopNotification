use crate::{model::Settings, work_calendar::is_workday};
use chrono::{Datelike, NaiveDate};

#[derive(Default)]
pub struct Form {
    pub saved: Settings,
    pub draft: Settings,
    invalid_interval: Option<String>,
    pub temporary: Option<NaiveDate>,
    pub paused: Option<NaiveDate>,
    // Scheduled days before today and in the whole year. Temporary work and
    // the off-work transition are applied separately without another year scan.
    year: Option<(NaiveDate, u32, u32)>,
}
impl Form {
    pub fn working(&self, day: NaiveDate) -> bool {
        is_workday(
            &self.saved,
            day,
            day.weekday().num_days_from_monday() as usize,
        )
    }
    pub fn left(&self, day: NaiveDate, second: i32) -> Option<i32> {
        crate::widget::seconds_left(
            self.saved.schedule().ok()?.start,
            self.temporary == Some(day) || self.working(day),
            second,
        )
    }
    pub fn interval_text(&self) -> String {
        self.invalid_interval
            .clone()
            .unwrap_or_else(|| self.draft.interval_minutes.to_string())
    }
    pub fn edit_interval(&mut self, text: String) {
        match text.parse::<u16>() {
            Ok(minutes) => {
                self.draft.interval_minutes = minutes;
                self.invalid_interval = None;
            }
            Err(_) => self.invalid_interval = Some(text),
        }
    }
    pub fn pending(&self) -> Result<Settings, String> {
        if self.invalid_interval.is_some() {
            return Err("提醒间隔应为 1～1440 分钟".into());
        }
        Ok(self.draft.clone())
    }
    pub fn dirty(&self) -> bool {
        self.invalid_interval.is_some() || self.saved != self.draft
    }
    pub fn undo(&mut self) {
        self.draft = self.saved.clone();
        self.invalid_interval = None;
    }
    #[cfg(test)]
    pub fn save(&mut self) -> Result<(), String> {
        let draft = self.pending()?;
        draft.schedule()?;
        self.accept(draft);
        Ok(())
    }
    pub fn accept(&mut self, s: Settings) {
        if s.days != self.saved.days
            || s.follow_holiday_calendar != self.saved.follow_holiday_calendar
        {
            self.year = None;
        }
        self.saved = s;
    }
    pub fn progress(&mut self, day: NaiveDate, second: i32) -> (u32, u32) {
        let (_, before, total) = match self.year {
            Some(cache) if cache.0 == day => cache,
            _ => {
                let (before, total) = self.scheduled_year(day);
                *self.year.insert((day, before, total))
            }
        };
        let done = self.left(day, second).is_some_and(|n| n <= 0);
        let extra = self.temporary == Some(day) && !self.working(day);
        (before + u32::from(done), total + u32::from(extra))
    }
    fn scheduled_year(&self, day: NaiveDate) -> (u32, u32) {
        let mut count = 0;
        let mut total = 0;
        for date in day
            .with_ordinal(1)
            .unwrap()
            .iter_days()
            .take_while(|d| d.year() == day.year())
        {
            if self.working(date) {
                total += 1;
                count += u32::from(date < day);
            }
        }
        (count, total)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, day).unwrap()
    }
    #[test]
    fn pause_and_draft_do_not_change_clock() {
        let mut d = Form {
            paused: Some(date(4)),
            ..Default::default()
        };
        d.draft.start_time = "17:30".into();
        assert_eq!(d.left(date(4), 66599), Some(1));
        assert_eq!(d.left(date(4), 66600), Some(0));
        assert_eq!(d.left(date(4), 66660), Some(-60));
        d.save().unwrap();
        assert_eq!(d.left(date(4), 66600), Some(-3600));
    }
    #[test]
    fn invalid_interval_blocks_the_whole_save_until_fixed_or_undone() {
        let mut d = Form::default();
        d.draft.start_time = "22:45".into();
        for input in ["", "bad", "-1", "0", "1441", "99999"] {
            d.edit_interval(input.into());
            assert!(d.save().is_err());
            assert_eq!(d.saved.start_time, "18:30");
            assert_eq!(d.interval_text(), input);
        }
        d.undo();
        assert!(!d.dirty());
        d.edit_interval("".into());
        assert!(d.dirty());
        d.edit_interval("15".into());
        d.save().unwrap();
        assert_eq!(d.saved.interval_minutes, 15);
    }
    #[test]
    fn invalid_changes_never_replace_saved() {
        let mut d = Form::default();
        d.draft.end_time = "12:00".into();
        assert!(d.save().is_err());
        assert_eq!(d.saved.end_time, "23:00");
    }
    #[test]
    fn temporary_work_expires_at_midnight() {
        let mut d = Form::default();
        d.draft.follow_holiday_calendar = true;
        d.save().unwrap();
        assert_eq!(d.left(date(1), 0), None);
        d.temporary = Some(date(1));
        assert_eq!(d.left(date(1), 0), Some(66600));
        assert_eq!(d.left(date(2), 0), None);
        assert_eq!(d.progress(date(1), 66600).0, 1);
    }
    #[test]
    fn progress_tracks_pause_schedule_and_temporary_work() {
        let mut d = Form::default();
        assert_eq!(d.progress(date(1), 66600), (1, 261));
        d.paused = Some(date(1));
        d.draft.days[4] = false;
        assert_eq!(d.progress(date(1), 66600), (1, 261));
        d.save().unwrap();
        assert_eq!(d.progress(date(1), 66600), (0, 208));
        d.temporary = Some(date(1));
        assert_eq!(d.progress(date(1), 66600), (1, 209));
        assert_eq!(d.progress(date(2), 0), (0, 208));
    }
    #[test]
    fn year_only_counts_today_after_offwork() {
        let mut d = Form::default();
        assert_eq!(d.progress(date(4), 66599), (1, 261));
        assert_eq!(d.progress(date(4), 66600), (2, 261));
    }
}
