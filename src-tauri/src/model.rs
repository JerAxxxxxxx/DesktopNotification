use crate::scheduler::{Clock, Schedule, Scheduler};
use chrono::{Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub start_time: String,
    pub end_time: String,
    pub interval_minutes: u16,
    // Configurations predating sedentary reminders keep them disabled.
    #[serde(default)]
    pub sedentary_minutes: u16,
    pub smart_breaks: bool,
    pub wrap_minutes: u16,
    pub days: [bool; 7],
    pub follow_holiday_calendar: bool,
    pub message: String,
    pub sound: bool,
    pub autostart: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_time: "18:30".into(),
            end_time: "23:00".into(),
            interval_minutes: 10,
            sedentary_minutes: 45,
            smart_breaks: true,
            wrap_minutes: 0,
            follow_holiday_calendar: false,
            days: [true, true, true, true, true, false, false],
            message: "今天也辛苦了，收拾一下，准备下班吧。".into(),
            sound: true,
            autostart: false,
        }
    }
}

impl Settings {
    pub fn schedule(&self) -> Result<Schedule, String> {
        fn minutes(value: &str) -> Result<u16, String> {
            let invalid = || "请输入有效的时间（HH:MM）".to_string();
            if value.len() != 5
                || value.as_bytes()[2] != b':'
                || !value
                    .bytes()
                    .enumerate()
                    .all(|(index, byte)| index == 2 || byte.is_ascii_digit())
            {
                return Err(invalid());
            }
            let hour: u16 = value
                .get(..2)
                .ok_or_else(invalid)?
                .parse()
                .map_err(|_| invalid())?;
            let minute: u16 = value
                .get(3..)
                .ok_or_else(invalid)?
                .parse()
                .map_err(|_| invalid())?;
            if hour >= 24 || minute >= 60 {
                return Err(invalid());
            }
            Ok(hour * 60 + minute)
        }
        if self.message.trim().is_empty() || self.message.chars().count() > 200 {
            return Err("提醒文案需要填写 1～200 个字符".into());
        }
        if !matches!(self.sedentary_minutes, 0 | 30 | 45 | 60) {
            return Err("久坐提醒间隔可选 30、45 或 60 分钟".into());
        }
        let schedule = Schedule {
            start: minutes(&self.start_time)?,
            end: minutes(&self.end_time)?,
            interval: self.interval_minutes,
            days: self.days,
        };
        schedule.validate()?;
        if !matches!(self.wrap_minutes, 0 | 5 | 10 | 15) || self.wrap_minutes > schedule.start {
            return Err("收尾提醒请选择同一天内提前 5、10 或 15 分钟".into());
        }
        Ok(schedule)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Daily {
    pub wrap_shown: bool,
    pub date: Option<i32>,
    pub paused: bool,
    pub next: Option<i64>,
    pub last_shown: Option<i64>,
    pub last_clock: Option<i64>,
    pub last_offset: Option<i32>,
}

impl From<&Scheduler> for Daily {
    fn from(s: &Scheduler) -> Self {
        Self {
            date: s.date,
            wrap_shown: s.wrap_shown,
            paused: s.paused,
            next: s.next,
            last_shown: s.last_shown,
            last_clock: s.last_clock,
            last_offset: s.last_offset,
        }
    }
}

impl Daily {
    pub fn restore(&self) -> Scheduler {
        Scheduler {
            wrap_shown: self.wrap_shown,
            date: self.date,
            paused: self.paused,
            next: self.next,
            last_shown: self.last_shown,
            last_clock: self.last_clock,
            last_offset: self.last_offset,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CountdownSkin {
    #[default]
    Classic,
    Cat,
    Dog,
    Chick,
    Dragon,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CountdownAppearance {
    pub skin: CountdownSkin,
    pub motion: bool,
    pub edge_peek: bool,
    pub holiday_outfit: bool,
    pub speech: bool,
}

impl Default for CountdownAppearance {
    fn default() -> Self {
        Self {
            skin: CountdownSkin::Classic,
            motion: false,
            edge_peek: false,
            holiday_outfit: true,
            speech: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub settings: Settings,
    pub daily: Daily,
    pub temporary_work_date: Option<chrono::NaiveDate>,
    pub countdown_position: Option<crate::position::Placement>,
    #[serde(rename = "countdownVisible")]
    pub countdown_visible: bool,
    pub countdown_appearance: CountdownAppearance,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            daily: Daily::default(),
            temporary_work_date: None,
            countdown_position: None,
            countdown_visible: true,
            countdown_appearance: CountdownAppearance::default(),
        }
    }
}

pub fn clock() -> Clock {
    let now = Local::now();
    Clock {
        date: now.date_naive().num_days_from_ce(),
        weekday: now.weekday().num_days_from_monday() as usize,
        second: now.num_seconds_from_midnight(),
        timestamp: now.timestamp(),
        offset: now.offset().local_minus_utc(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub sedentary_at: Option<i64>,
    pub sedentary_snoozed: bool,
    pub sedentary_idle: bool,
    pub double_click_ms: u32,
    pub temporary_work_date: Option<chrono::NaiveDate>,
    pub settings: Settings,
    pub countdown_visible: bool,
    pub countdown_appearance: CountdownAppearance,
    pub paused: bool,
    pub phase: String,
    pub next_at: Option<i64>,
    pub warning: Option<String>,
    pub config_path: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_configs_get_idle_detection_without_new_alerts() {
        let mut s: Settings = serde_json::from_str(r#"{"sedentaryMinutes":30}"#).unwrap();
        assert!(s.smart_breaks);
        assert_eq!((s.sedentary_minutes, s.wrap_minutes), (30, 0));
        for minutes in [5, 10, 15] {
            s.wrap_minutes = minutes;
            assert!(s.schedule().is_ok());
        }
        s.wrap_minutes = 13;
        assert!(s.schedule().is_err());
        s.wrap_minutes = 15;
        s.start_time = "00:10".into();
        assert!(s.schedule().is_err());
    }

    #[test]
    fn countdown_is_visible_for_old_settings_and_can_stay_hidden() {
        let old: Saved = serde_json::from_str(r#"{"settings":{"startTime":"17:30"}}"#).unwrap();
        assert!(old.countdown_visible);
        assert_eq!(old.countdown_appearance.skin, CountdownSkin::Classic);
        assert!(!old.countdown_appearance.motion);
        assert!(!old.countdown_appearance.edge_peek);
        assert!(old.countdown_appearance.holiday_outfit);
        assert!(!old.countdown_appearance.speech);
        assert_eq!(old.settings.start_time, "17:30");
        assert_eq!(old.settings.sedentary_minutes, 0);

        let hidden = Saved {
            countdown_visible: false,
            countdown_appearance: CountdownAppearance {
                skin: CountdownSkin::Cat,
                motion: true,
                edge_peek: true,
                holiday_outfit: false,
                speech: true,
            },
            ..old
        };
        let round_trip: Saved =
            serde_json::from_str(&serde_json::to_string(&hidden).unwrap()).unwrap();
        assert!(!round_trip.countdown_visible);
        assert_eq!(round_trip.countdown_appearance.skin, CountdownSkin::Cat);
        assert!(round_trip.countdown_appearance.motion);
        assert!(round_trip.countdown_appearance.edge_peek);
        assert!(!round_trip.countdown_appearance.holiday_outfit);
        assert!(round_trip.countdown_appearance.speech);
    }

    #[test]
    fn pet_skins_survive_restarting_from_saved_settings() {
        for skin in ["dog", "chick", "dragon"] {
            let mut appearance =
                serde_json::json!({ "skin": skin, "motion": true, "edgePeek": false });
            let saved: Saved = serde_json::from_value(serde_json::json!({
                "countdown_appearance": appearance
            }))
            .unwrap();
            appearance["holidayOutfit"] = true.into();
            appearance["speech"] = false.into();
            assert_eq!(
                serde_json::to_value(saved.countdown_appearance).unwrap(),
                appearance
            );
        }
    }

    #[test]
    fn time_parser_rejects_signed_and_non_clock_values() {
        for invalid in ["+1:00", "18:60", "24:00", "8:00", "今天下班", "18:0a"] {
            let settings = Settings {
                start_time: invalid.into(),
                ..Settings::default()
            };
            assert!(
                settings.schedule().is_err(),
                "accepted invalid time: {invalid}"
            );
        }
    }

    #[test]
    fn serialized_daily_pause_survives_restart_and_expires_next_day() {
        let saved = Saved {
            daily: Daily {
                date: Some(1),
                paused: true,
                ..Daily::default()
            },
            ..Saved::default()
        };
        let data = serde_json::to_string(&saved).unwrap();
        let loaded: Saved = serde_json::from_str(&data).unwrap();
        let config = loaded.settings.schedule().unwrap();
        let mut scheduler = loaded.daily.restore();
        let now = Clock {
            date: 1,
            weekday: 0,
            second: 18 * 3600 + 30 * 60,
            timestamp: 86400 + 18 * 3600 + 30 * 60,
            offset: 0,
        };
        assert!(!scheduler.tick(&config, now, |_| true));
        assert!(scheduler.tick(
            &config,
            Clock {
                date: 2,
                weekday: 1,
                timestamp: now.timestamp + 86400,
                ..now
            },
            |_| true
        ));
    }

    #[test]
    fn settings_reject_blank_and_overlong_reminder_text() {
        let mut settings = Settings {
            message: "  ".into(),
            ..Settings::default()
        };
        assert!(settings.schedule().is_err());
        settings.message = "下".repeat(201);
        assert!(settings.schedule().is_err());
        settings.message = "下".repeat(200);
        assert!(settings.schedule().is_ok());
    }
}
