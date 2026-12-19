use crate::model::Settings;
use std::time::{Duration, Instant};

pub const VISIBLE_FOR: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    WrapUp { minutes: u16 },
    Offwork { overtime_minutes: u32 },
    Preview,
    Sedentary,
}

impl CardKind {
    pub fn can_defer(self, schedule: &crate::scheduler::Schedule, second: u32) -> bool {
        match self {
            Self::Sedentary => second + 300 < u32::from(schedule.start) * 60,
            Self::Offwork { .. } => {
                second + u32::from(schedule.interval) * 60 < u32::from(schedule.end) * 60
            }
            Self::Preview => true,
            Self::WrapUp { .. } => false,
        }
    }

    pub fn offwork(start_minute: u16, second_of_day: u32) -> Self {
        Self::Offwork {
            overtime_minutes: (second_of_day / 60).saturating_sub(u32::from(start_minute)),
        }
    }
}

pub struct ReminderCard {
    pub id: u32,
    pub kind: CardKind,
    pub message: String,
    pub interval_minutes: u16,
}

#[derive(Default)]
pub struct ReminderLifetime {
    sequence: u32,
    active: Option<(Instant, ReminderCard)>,
}

impl ReminderLifetime {
    pub fn show(&mut self, now: Instant, settings: &Settings, kind: CardKind) -> Instant {
        let deadline = now + VISIBLE_FOR;
        self.sequence = self.sequence.wrapping_add(1);
        self.active = Some((
            deadline,
            ReminderCard {
                id: self.sequence,
                kind,
                message: match kind {
                    CardKind::WrapUp { minutes } => {
                        format!("还有 {minutes} 分钟下班，记得保存文件、提交代码，整理明天的待办。")
                    }
                    CardKind::Sedentary => "休息一下，起来走两步吧。".into(),
                    CardKind::Preview
                    | CardKind::Offwork {
                        overtime_minutes: 0,
                    } => settings.message.clone(),
                    CardKind::Offwork { overtime_minutes } => {
                        let hours = overtime_minutes / 60;
                        let minutes = overtime_minutes % 60;
                        match (hours, minutes) {
                            (0, _) => format!("你已加班 {minutes} 分钟。"),
                            (_, 0) => format!("你已加班 {hours} 小时。"),
                            _ => format!("你已加班 {hours} 小时 {minutes} 分钟。"),
                        }
                    }
                },
                interval_minutes: settings.interval_minutes,
            },
        ));
        deadline
    }

    pub fn card(&self) -> Option<&ReminderCard> {
        self.active.as_ref().map(|(_, card)| card)
    }

    pub fn action<'a>(&self, id: u32, action: &'a str) -> Option<&'a str> {
        let card = self.card().filter(|card| card.id == id)?;
        match (card.kind, action) {
            (CardKind::Offwork { .. }, "pause" | "snooze")
            | (CardKind::Sedentary, "snoozeSedentary") => Some(action),
            (_, "dismiss") | (CardKind::Preview | CardKind::Sedentary, "pause" | "snooze") => {
                Some("dismiss")
            }
            _ => None,
        }
    }

    pub fn clear(&mut self) {
        self.active = None;
    }

    pub fn invalidated_by_save(&self, schedule_changed: bool, sedentary_enabled: bool) -> bool {
        self.card().is_some_and(|card| match card.kind {
            CardKind::Offwork { .. } | CardKind::WrapUp { .. } => schedule_changed,
            CardKind::Sedentary => !sedentary_enabled,
            CardKind::Preview => false,
        })
    }

    pub fn should_hide(&self, deadline: Instant, now: Instant) -> bool {
        self.active
            .as_ref()
            .is_some_and(|(end, _)| *end == deadline && now >= deadline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_up_has_no_pause_or_snooze_side_effects() {
        let mut cards = ReminderLifetime::default();
        cards.show(
            Instant::now(),
            &Settings::default(),
            CardKind::WrapUp { minutes: 10 },
        );
        let card = cards.card().unwrap();
        assert!(card.message.contains("10 分钟"));
        assert_eq!(cards.action(card.id, "snooze"), None);
        assert_eq!(cards.action(card.id, "pause"), None);
        assert_eq!(cards.action(card.id, "dismiss"), Some("dismiss"));
    }

    #[test]
    fn later_is_not_offered_at_or_beyond_cutoff() {
        let c = Settings::default().schedule().unwrap();
        let off = CardKind::offwork(1110, 82000);
        assert!(off.can_defer(&c, 22 * 3600 + 49 * 60 + 59));
        assert!(!off.can_defer(&c, 22 * 3600 + 50 * 60));
        assert!(CardKind::Sedentary.can_defer(&c, 18 * 3600 + 24 * 60 + 59));
        assert!(!CardKind::Sedentary.can_defer(&c, 18 * 3600 + 25 * 60));
        assert!(!CardKind::WrapUp { minutes: 10 }.can_defer(&c, 0));
    }

    #[test]
    fn only_the_live_sedentary_card_can_postpone_a_break() {
        let mut cards = ReminderLifetime::default();
        let settings = Settings::default();
        cards.show(Instant::now(), &settings, CardKind::Sedentary);
        let id = cards.card().unwrap().id;
        assert_eq!(cards.action(id, "snoozeSedentary"), Some("snoozeSedentary"));
        cards.show(Instant::now(), &settings, CardKind::offwork(0, 0));
        assert_eq!(cards.action(id, "snoozeSedentary"), None);
        let new_id = cards.card().unwrap().id;
        assert_eq!(cards.action(new_id, "snoozeSedentary"), None);
        assert_eq!(cards.action(new_id, "resume"), None);
    }

    #[test]
    fn settings_only_close_cards_whose_actions_are_no_longer_valid() {
        let settings = Settings::default();
        let mut lifetime = ReminderLifetime::default();
        let now = Instant::now();
        lifetime.show(now, &settings, CardKind::offwork(1080, 64800));
        assert!(!lifetime.invalidated_by_save(false, false));
        assert!(lifetime.invalidated_by_save(true, false));
        lifetime.show(now, &settings, CardKind::Sedentary);
        assert!(!lifetime.invalidated_by_save(true, true));
        assert!(lifetime.invalidated_by_save(false, false));
        lifetime.show(now, &settings, CardKind::Preview);
        assert!(!lifetime.invalidated_by_save(true, false));
    }

    #[test]
    fn offwork_copy_uses_full_minutes_since_the_configured_end_of_work() {
        let settings = Settings {
            message: "到点收工".into(),
            ..Settings::default()
        };
        let start = 18 * 60 + 30;
        let mut lifetime = ReminderLifetime::default();
        for (elapsed, minutes, expected) in [
            (0, 0, "到点收工"),
            (59, 0, "到点收工"),
            (60, 1, "你已加班 1 分钟。"),
            (3600, 60, "你已加班 1 小时。"),
            (4259, 70, "你已加班 1 小时 10 分钟。"),
        ] {
            let kind = CardKind::offwork(start, u32::from(start) * 60 + elapsed);
            lifetime.show(Instant::now(), &settings, kind);
            let card = lifetime.card().unwrap();
            assert!(
                card.kind
                    == CardKind::Offwork {
                        overtime_minutes: minutes
                    }
            );
            assert_eq!(card.message, expected);
            assert_eq!(lifetime.action(card.id, "snooze"), Some("snooze"));
        }
    }

    #[test]
    fn preview_and_stale_clicks_cannot_pause_or_snooze_real_reminders() {
        let mut lifetime = ReminderLifetime::default();
        let now = Instant::now();
        let settings = crate::model::Settings::default();
        lifetime.show(now, &settings, CardKind::Preview);
        let preview = lifetime.card().unwrap().id;
        assert_eq!(lifetime.action(preview, "pause"), Some("dismiss"));
        assert_eq!(lifetime.action(preview, "snooze"), Some("dismiss"));
        lifetime.show(
            now + Duration::from_secs(1),
            &settings,
            CardKind::Offwork {
                overtime_minutes: 1,
            },
        );
        let real = lifetime.card().unwrap().id;
        assert_eq!(lifetime.action(preview, "pause"), None);
        assert_eq!(lifetime.action(real, "pause"), Some("pause"));
        assert_eq!(lifetime.action(real, "snooze"), Some("snooze"));
        lifetime.clear();
        assert_eq!(lifetime.action(real, "snooze"), None);
    }

    #[test]
    fn sedentary_card_cannot_pause_offwork_reminders() {
        let mut lifetime = ReminderLifetime::default();
        lifetime.show(Instant::now(), &Settings::default(), CardKind::Sedentary);
        let id = lifetime.card().unwrap().id;
        assert_eq!(lifetime.action(id, "pause"), Some("dismiss"));
        assert_eq!(lifetime.action(id, "snooze"), Some("dismiss"));
    }

    #[test]
    fn closes_only_after_the_card_has_been_visible_for_fifteen_seconds() {
        let shown = Instant::now();
        let mut lifetime = ReminderLifetime::default();
        let deadline = lifetime.show(
            shown,
            &Settings::default(),
            CardKind::Offwork {
                overtime_minutes: 0,
            },
        );
        assert!(!lifetime.should_hide(deadline, shown + Duration::from_millis(14_999)));
        assert!(lifetime.should_hide(deadline, shown + Duration::from_secs(15)));
    }

    #[test]
    fn old_timers_cannot_hide_a_new_or_manually_closed_card() {
        let shown = Instant::now();
        let mut lifetime = ReminderLifetime::default();
        let old = lifetime.show(shown, &Settings::default(), CardKind::Preview);
        let new = lifetime.show(
            shown + Duration::from_secs(10),
            &Settings::default(),
            CardKind::Offwork {
                overtime_minutes: 0,
            },
        );
        assert!(!lifetime.should_hide(old, new));
        assert!(lifetime.should_hide(new, new));
        lifetime.clear();
        assert!(!lifetime.should_hide(new, new));
    }
}
