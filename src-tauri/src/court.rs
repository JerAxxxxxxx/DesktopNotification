use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Record {
    pub date: Option<NaiveDate>,
    pub streak: u32,
    pub best: u32,
}
impl Record {
    pub fn score(&mut self, day: NaiveDate, hit: bool) {
        if self.date != Some(day) {
            *self = Self {
                date: Some(day),
                ..Default::default()
            };
        }
        self.streak = if hit {
            self.streak.saturating_add(1)
        } else {
            0
        };
        self.best = self.best.max(self.streak);
    }
}
fn power(ms: u64) -> f32 {
    1. - (ms % 2000).abs_diff(1000) as f32 / 1000.
}
fn result(x: f32, rim: f32) -> &'static str {
    if x < rim - 4. {
        "轻了"
    } else if x > rim + 4. {
        "重了"
    } else {
        "命中"
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meter_reverses_and_includes_both_edges() {
        assert_eq!(
            [power(0), power(500), power(1000), power(1500), power(2000)],
            [0., 0.5, 1., 0.5, 0.]
        );
        for rim in [76., 68., 84.] {
            for dx in [-4., 4.] {
                assert_eq!(result(rim + dx, rim), "命中");
            }
            assert_eq!(result(rim + 4.1, rim), "重了");
            assert_eq!(result(rim - 4.1, rim), "轻了");
        }
    }
    #[test]
    fn high_score_survives_miss_and_expires_tomorrow() {
        let day = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let mut r = Record::default();
        for hit in [true, true, false, true] {
            r.score(day, hit);
        }
        assert_eq!((r.streak, r.best), (1, 2));
        r.score(day.succ_opt().unwrap(), true);
        assert_eq!((r.streak, r.best), (1, 1));
    }
}

use std::time::{Duration, Instant};
#[derive(Default)]
pub struct Game {
    pub shots: Vec<bool>,
    pub record: Record,
    pub charging: Option<Instant>,
    pub flight: Option<(Instant, f32)>,
    pub unsaved: bool,
}
impl Game {
    pub fn rim(&self) -> f32 {
        [76., 68., 84.][self.shots.len().min(2)]
    }
    pub fn busy(&self) -> bool {
        self.charging.is_some() || self.flight.is_some()
    }
    pub fn strength(&self) -> f32 {
        if let Some((_, x)) = self.flight {
            return (x - 50.) / 44.;
        }
        self.charging
            .map_or(0., |start| power(start.elapsed().as_millis() as u64))
    }
    pub fn press(&mut self) {
        if self.busy() {
            return;
        }
        if self.shots.len() == 3 {
            self.shots.clear();
            return;
        }
        self.charging = Some(Instant::now());
    }
    pub fn release(&mut self, app: &tauri::AppHandle) {
        let x = 50. + 44. * self.strength();
        if self.charging.take().is_none() {
            return;
        }
        self.flight = Some((Instant::now(), x));
        self.record.score(
            chrono::Local::now().date_naive(),
            result(x, self.rim()) == "命中",
        );
        self.unsaved = crate::extras::update(app, |p| p.record = Some(self.record)).is_err();
    }
    pub fn tick(&mut self) {
        if let Some((when, x)) = self.flight
            && when.elapsed() >= Duration::from_millis(1350)
        {
            self.shots.push(result(x, self.rim()) == "命中");
            self.flight = None;
        }
    }
    pub fn ball(&self) -> (f32, f32, f32, &str) {
        let Some((at, x)) = self.flight else {
            return (31., 28., 0., "");
        };
        let t = at.elapsed().as_secs_f32() / 0.6;
        let label = result(x, self.rim());
        let x = x.min(self.rim() + 6.);
        let angle = -360. * t;
        if t < 1. {
            return (
                29. + (x - 29.) * t,
                24. + 8. * t - 62. * t * (1. - t),
                angle,
                "",
            );
        }
        let fall = ((t - 1.) * 2.5).min(1.);
        let bounce = ((t - 1.4) * 2.8).clamp(0., 1.);
        let hit = label == "命中";
        let short = x < self.rim() - 14.;
        let dx = if short {
            6. * fall + 5. * bounce
        } else if hit {
            (self.rim() - x) * fall
        } else {
            -12. * fall - 4. * bounce
        };
        let dy = 16. * fall
            - (if hit || short { 2. } else { 34. }) * fall * (1. - fall)
            - 17. * bounce * (1. - bounce);
        (x + dx, 32. + dy, angle, label)
    }
}
