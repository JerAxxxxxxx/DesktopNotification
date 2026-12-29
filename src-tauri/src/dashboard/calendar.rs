use chrono::{Datelike, Months, NaiveDate as Date};

pub struct Day {
    pub kind: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub lunar: &'static str,
    pub term: &'static str,
    pub festivals: &'static str,
    pub good: &'static str,
    pub avoid: &'static str,
}
include!(concat!(env!("OUT_DIR"), "/dashboard_dates.rs"));

pub fn today() -> Date {
    (chrono::Utc::now() + chrono::Duration::hours(8)).date_naive()
}
pub fn entry(d: Date) -> Option<&'static Day> {
    DAYS.get(usize::try_from((d - FIRST).num_days()).ok()?)
}
pub fn rest(mut d: Date) -> Option<(Date, &'static str)> {
    while let Some(day) = entry(d) {
        if matches!(day.kind, "holiday" | "weekend") {
            return Some((d, day.name));
        }
        d = d.succ_opt()?;
    }
    None
}
pub fn shift(d: Date, forward: bool) -> Option<Date> {
    let first = d.with_day(1)?;
    let m = Months::new(1);
    let next = if forward {
        first.checked_add_months(m)?
    } else {
        first.checked_sub_months(m)?
    };
    entry(next).map(|_| next)
}
pub fn holidays(d: Date) -> &'static [(Date, Date, &'static str)] {
    &HOLIDAYS[HOLIDAYS.partition_point(|&(_, end, _)| end < d)..]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(s: &str) -> Date {
        s.parse().unwrap()
    }
    #[test]
    fn public_calendar_includes_today_but_skips_makeup_saturday() {
        assert_eq!(rest(d("2027-05-08")), Some((d("2027-05-09"), "周末")));
        assert_eq!(rest(d("2027-05-01")), Some((d("2027-05-01"), "劳动节")));
        assert_eq!(rest(d("2026-12-31")), Some((d("2027-01-01"), "元旦")));
        assert!(rest(d("2027-12-31")).is_none());
    }
    #[test]
    fn month_change_handles_year_and_coverage_limits() {
        assert_eq!(shift(d("2026-12-31"), true), Some(d("2027-01-01")));
        assert_eq!(shift(d("2027-01-31"), false), Some(d("2026-12-01")));
        assert_eq!(shift(d("2027-12-01"), true), None);
        assert_eq!(shift(d("2026-01-01"), false), None);
    }
    #[test]
    fn offline_table_matches_calendar_fixtures() {
        let spring = entry(d("2027-02-06")).unwrap();
        assert_eq!(spring.lunar, "丁未年 正月初一");
        assert_eq!(spring.label, "正月");
        assert_eq!(entry(d("2027-02-04")).unwrap().term, "立春");
        assert_eq!(entry(d("2027-12-25")).unwrap().festivals, "圣诞节");
        let makeup = entry(d("2027-05-08")).unwrap();
        assert_eq!(makeup.kind, "makeup");
        assert_eq!(makeup.name, "劳动节");
        assert!(makeup.good.contains("沐浴"));
        assert_eq!(makeup.avoid, "诸事不宜");
        assert!(entry(d("2028-01-01")).is_none());
    }
    #[test]
    fn holidays_keep_ongoing_and_skip_finished() {
        let list = holidays(d("2027-02-07"));
        assert_eq!(
            list.first(),
            Some(&(d("2027-02-05"), d("2027-02-13"), "春节"))
        );
        assert_eq!(holidays(d("2027-02-14")).first().unwrap().2, "清明节");
        assert!(holidays(d("2027-10-08")).is_empty());
    }
}
