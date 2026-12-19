mod desktop;
pub(super) use desktop::{check_display, hide, show};
pub mod render;
use crate::scheduler::{Clock, Schedule};

use chrono::{Datelike, NaiveDate};
include!(concat!(env!("OUT_DIR"), "/widget_dates.rs"));

fn remaining(schedule: &Schedule, now: Clock) -> Option<i32> {
    schedule.days[now.weekday].then_some(i32::from(schedule.start) * 60 - now.second as i32)
}

fn outfit(date: NaiveDate) -> Option<usize> {
    let row = FESTIVALS.get((date.year() - 1901) as usize)?;
    let md = |d: NaiveDate| (d.month() * 100 + d.day()) as u16;
    if row.contains(&md(date)) {
        return None;
    }
    (1..=7).find_map(|offset| {
        row.iter()
            .position(|&day| day == md(date + chrono::Days::new(offset)))
    })
}

fn phase(remaining: Option<i32>) -> (&'static str, String) {
    let Some(left) = remaining else {
        return ("dayOff", "休息日".into());
    };
    let seconds = left.unsigned_abs();
    let state = if left <= 0 {
        "overtime"
    } else if left <= 1800 {
        "soon"
    } else {
        "counting"
    };
    let prefix = if left <= 0 { "+" } else { "" };
    (
        state,
        format!(
            "{prefix}{:02}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn countdown_ignores_reminder_cutoff_and_handles_a_new_rest_day() {
        let schedule = Schedule {
            start: 1110,
            end: 1380,
            interval: 10,
            days: [true, true, true, true, true, false, false],
        };
        let mut clock = Clock {
            date: 739968,
            weekday: 4,
            second: 64800,
            timestamp: 0,
            offset: 0,
        };
        assert_eq!(remaining(&schedule, clock), Some(1800));
        clock.second = 66600;
        assert_eq!(remaining(&schedule, clock), Some(0));
        clock.second = 86399;
        assert_eq!(remaining(&schedule, clock), Some(-19799));
        clock.date += 1;
        clock.weekday += 1;
        clock.second = 0;
        assert_eq!(remaining(&schedule, clock), None);
    }
    #[test]
    fn hats_follow_the_lunar_calendar_and_stop_on_the_festival() {
        for (day, expected) in [
            ("2026-12-18", Some(0)),
            ("2026-12-25", None),
            ("2026-12-26", Some(5)),
            ("2027-01-30", Some(1)),
            ("2027-02-06", None),
            ("2027-06-08", Some(2)),
            ("2027-09-14", Some(3)),
            ("2027-10-31", Some(4)),
        ] {
            assert_eq!(outfit(day.parse().unwrap()), expected, "{day}");
        }
    }
}
#[cfg(test)]
#[test]
fn phase_boundaries_match_the_compact_widget() {
    for (remaining, state, text) in [
        (Some(1801), "counting", "00:30:01"),
        (Some(1800), "soon", "00:30:00"),
        (Some(1), "soon", "00:00:01"),
        (Some(0), "overtime", "+00:00:00"),
        (Some(-3723), "overtime", "+01:02:03"),
        (None, "dayOff", "休息日"),
    ] {
        let actual = phase(remaining);
        assert_eq!((actual.0, actual.1.as_str()), (state, text));
    }
}

fn line(seconds: Option<i32>, index: usize, hat: Option<usize>) -> String {
    let picks: &[&str] = match seconds {
        None => &["今天好好休息", "再睡五分钟", "出去晒晒太阳"],
        Some(..=-7200) => &["很晚啦，早点回", "记得吃点东西"],
        Some(..=-3600) => &["加班满一小时啦", "伸个懒腰吧"],
        Some(..=0) => &["辛苦啦", "我陪你收个尾"],
        Some(..=300) => &["准备收工啦"],
        Some(..=1800) => &["快下班啦", "晚上吃什么呀"],
        _ if index.is_multiple_of(3) && hat.is_some() => {
            return format!("{}快到啦", NAMES[hat.unwrap()]);
        }
        _ => &["喝口水吧", "看看窗外吧", "今天也陪着你", "肩膀放松点"],
    };
    picks[index % picks.len()].into()
}

fn caption(start: u16, seconds: Option<i32>) -> String {
    let time = format!("{:02}:{:02}", start / 60, start % 60);
    match seconds {
        None => "今天休息".into(),
        Some(1..) => format!("今天 {time} 下班"),
        Some(-59..=0) => format!("已到下班时间 · {time}"),
        Some(s) => {
            let minutes = s.unsigned_abs() / 60;
            let duration = match (minutes / 60, minutes % 60) {
                (0, m) => format!("{m} 分钟"),
                (h, 0) => format!("{h} 小时"),
                (h, m) => format!("{h} 小时 {m} 分钟"),
            };
            format!("从 {time} 起计 · 已加班 {duration}")
        }
    }
}

#[test]
fn hover_shows_the_schedule_and_only_complete_overtime_minutes() {
    for (left, text) in [
        (None, "今天休息"),
        (Some(1), "今天 18:30 下班"),
        (Some(-59), "已到下班时间 · 18:30"),
        (Some(-60), "从 18:30 起计 · 已加班 1 分钟"),
        (Some(-3600), "从 18:30 起计 · 已加班 1 小时"),
        (Some(-4259), "从 18:30 起计 · 已加班 1 小时 10 分钟"),
    ] {
        assert_eq!(caption(1110, left), text);
    }
}
