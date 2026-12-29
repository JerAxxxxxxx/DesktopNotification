mod desktop;
pub(super) use desktop::{active, check_display, hide, motion_enabled, show, start_game};
pub mod render;
use crate::scheduler::{Clock, Schedule};

use chrono::{Datelike, NaiveDate};
include!(concat!(env!("OUT_DIR"), "/widget_dates.rs"));

pub(crate) fn remaining(schedule: &Schedule, now: Clock) -> Option<i32> {
    seconds_left(
        schedule.start,
        schedule.days[now.weekday],
        now.second as i32,
    )
}

pub(crate) fn seconds_left(start: u16, working: bool, second: i32) -> Option<i32> {
    working.then_some(i32::from(start) * 60 - second)
}

pub(crate) fn break_badge(
    settings: &crate::model::Settings,
    now: Clock,
    left: Option<i32>,
) -> Option<&'static str> {
    // The countdown already incorporates today's calendar and temporary work override.
    if now.weekday > 4 || now.second < 12 * 3600 || left? <= 0 {
        return None;
    }
    let mut date = NaiveDate::from_num_days_from_ce_opt(now.date)?;
    for weekday in now.weekday + 1..=5 {
        date = date.succ_opt()?;
        if crate::work_calendar::is_workday(settings, date, weekday)
            || (weekday == 4 && !crate::work_calendar::is_holiday(date))
        {
            return None;
        }
    }
    Some(if now.weekday == 4 { "周五" } else { "节前" })
}

pub(crate) fn outfit(date: NaiveDate) -> Option<usize> {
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

pub(crate) fn phase(remaining: Option<i32>) -> (&'static str, String) {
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
    fn holiday_eve_requires_a_holiday_friday_and_no_work_through_saturday() {
        let mut settings = crate::model::Settings {
            follow_holiday_calendar: true,
            ..Default::default()
        };
        let noon = |date: &str| {
            let d = date.parse::<NaiveDate>().unwrap();
            Clock {
                date: d.num_days_from_ce(),
                weekday: d.weekday().num_days_from_monday() as usize,
                second: 43200,
                timestamp: 0,
                offset: 0,
            }
        };
        let thursday = noon("2026-12-31");
        assert_eq!(break_badge(&settings, thursday, Some(3600)), Some("节前"));
        assert_eq!(
            break_badge(&settings, noon("2026-09-30"), Some(1200)),
            Some("节前")
        );
        assert_eq!(
            break_badge(&settings, noon("2027-02-04"), Some(1)),
            Some("节前")
        );
        assert_eq!(break_badge(&settings, noon("2026-12-30"), Some(1)), None);
        assert_eq!(break_badge(&settings, noon("2027-06-08"), Some(1)), None);
        assert_eq!(break_badge(&settings, thursday, None), None);
        assert_eq!(break_badge(&settings, thursday, Some(0)), None);
        assert_eq!(
            break_badge(
                &settings,
                Clock {
                    second: 43199,
                    ..thursday
                },
                Some(1)
            ),
            None
        );
        settings.follow_holiday_calendar = false;
        assert_eq!(break_badge(&settings, thursday, Some(1)), None);
        settings.days[4] = false;
        assert_eq!(break_badge(&settings, thursday, Some(1)), Some("节前"));
        assert_eq!(break_badge(&settings, noon("2026-12-24"), Some(1)), None);
        settings.days[5] = true;
        assert_eq!(break_badge(&settings, thursday, Some(1)), None);
    }

    #[test]
    fn friday_only_before_offwork_and_a_free_saturday() {
        let mut settings = crate::model::Settings::default();
        let friday = |date: &str, second| Clock {
            date: date.parse::<NaiveDate>().unwrap().num_days_from_ce(),
            weekday: 4,
            second,
            timestamp: 0,
            offset: 0,
        };
        let noon = friday("2027-05-07", 43200);
        assert_eq!(break_badge(&settings, noon, Some(1)), Some("周五"));
        assert_eq!(break_badge(&settings, noon, None), None);
        assert_eq!(break_badge(&settings, noon, Some(0)), None);
        assert_eq!(
            break_badge(
                &settings,
                Clock {
                    second: 43199,
                    ..noon
                },
                Some(100)
            ),
            None
        );
        assert_eq!(
            break_badge(&settings, Clock { weekday: 3, ..noon }, Some(1)),
            None
        );
        settings.follow_holiday_calendar = true;
        assert_eq!(break_badge(&settings, noon, Some(1)), None);
        assert_eq!(
            break_badge(&settings, friday("2027-05-14", 60000), Some(1800)),
            Some("周五")
        );
        settings.follow_holiday_calendar = false;
        settings.days[5] = true;
        assert_eq!(break_badge(&settings, noon, Some(1)), None);
    }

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

pub(crate) fn line(
    seconds: Option<i32>,
    index: usize,
    hat: Option<usize>,
    badge: Option<&str>,
) -> String {
    let picks: &[&str] = match seconds {
        None => &["今天好好休息", "再睡五分钟", "出去晒晒太阳"],
        Some(..=-7200) => &["很晚啦，早点回", "记得吃点东西"],
        Some(..=-3600) => &["加班满一小时啦", "伸个懒腰吧"],
        Some(..=0) => &["辛苦啦", "我陪你收个尾"],
        Some(..=1800) if badge == Some("节前") => &["假期倒计时！", "马上就放假啦"],
        Some(_) if badge == Some("节前") => &["假期去哪玩？", "明天睡个懒觉", "放假在望！"],
        Some(..=1800) if badge == Some("周五") => &["周末倒计时！", "马上就放假啦"],
        Some(_) if badge == Some("周五") => &["周末去哪玩？", "明天睡个懒觉", "周五快乐！"],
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
