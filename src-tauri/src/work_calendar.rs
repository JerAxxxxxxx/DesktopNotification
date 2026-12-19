use crate::model::Settings;
use chrono::NaiveDate;
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Deserialize)]
struct Holiday {
    start: NaiveDate,
    end: NaiveDate,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkCalendar {
    first_date: NaiveDate,
    last_date: NaiveDate,
    holidays: Vec<Holiday>,
    make_up_days: HashMap<NaiveDate, String>,
}

static CALENDAR: LazyLock<WorkCalendar> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../src/work-calendar.json"))
        .expect("invalid embedded calendar")
});

pub fn is_holiday(date: NaiveDate) -> bool {
    CALENDAR
        .holidays
        .iter()
        .any(|h| h.start <= date && date <= h.end)
}

pub fn is_workday(settings: &Settings, date: NaiveDate, weekday: usize) -> bool {
    if !settings.follow_holiday_calendar || date < CALENDAR.first_date || date > CALENDAR.last_date
    {
        return settings.days[weekday];
    }
    CALENDAR.make_up_days.contains_key(&date) || (weekday < 5 && !is_holiday(date))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn holiday_and_makeup_replace_the_weekly_rule_only_in_known_years() {
        let settings = Settings {
            follow_holiday_calendar: true,
            ..Settings::default()
        };
        assert!(!is_workday(&settings, "2027-05-03".parse().unwrap(), 0));
        assert!(is_workday(&settings, "2027-05-08".parse().unwrap(), 5));
        assert!(is_workday(&settings, "2028-01-03".parse().unwrap(), 0));
    }
}
