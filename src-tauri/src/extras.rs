use crate::court::Record;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
#[derive(Default, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    #[default]
    Fixed,
    Earlier,
    Later,
}
#[derive(Default, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Payday {
    pub day: u32,
    pub rule: Rule,
}
impl Payday {
    pub fn next(self, today: NaiveDate) -> Option<(NaiveDate, bool)> {
        use chrono::{Datelike, Months};
        if !(1..=31).contains(&self.day) {
            return None;
        }
        let mut month = today.with_day(1)?.checked_sub_months(Months::new(1))?;
        for _ in 0..4 {
            let next = month.checked_add_months(Months::new(1))?;
            let mut day = month.with_day(self.day).unwrap_or(next.pred_opt()?);
            month = next;
            let mut estimate = false;
            if self.rule != Rule::Fixed {
                loop {
                    let work = match crate::dashboard::calendar::entry(day) {
                        Some(d) => matches!(d.kind, "work" | "makeup"),
                        None => {
                            estimate = true;
                            day.weekday().num_days_from_monday() < 5
                        }
                    };
                    if work {
                        break;
                    }
                    day = if self.rule == Rule::Earlier {
                        day.pred_opt()?
                    } else {
                        day.succ_opt()?
                    };
                }
            }
            if day >= today {
                return Some((day, estimate));
            }
        }
        None
    }
}
#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Extras {
    pub payday: Option<Payday>,
    pub record: Option<Record>,
}
// These were two independent localStorage entries. A bad value must not
// prevent the other one from being recovered.
#[derive(Deserialize)]
pub struct Legacy {
    payday: Option<String>,
    record: Option<String>,
}
impl Extras {
    fn merge(&mut self, old: Legacy) -> String {
        fn import_one<T: serde::de::DeserializeOwned>(
            slot: &mut Option<T>,
            json: Option<String>,
            valid: impl FnOnce(&T) -> bool,
        ) -> &'static str {
            let Some(raw) = json else {
                return "未找到";
            };
            if slot.is_some() {
                return "保留现有设置";
            }
            let Some(value) = serde_json::from_str(&raw).ok().filter(valid) else {
                return "旧数据无效";
            };
            *slot = Some(value);
            "已导入"
        }
        let pay = import_one(&mut self.payday, old.payday, |p| p.day <= 31);
        let record = import_one(&mut self.record, old.record, |r| {
            r.date.is_some() && r.best >= r.streak
        });
        format!("发薪日{pay}，罚球纪录{record}")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shifts_across_new_year_and_respects_makeup() {
        let fixed = Payday {
            day: 31,
            rule: Rule::Fixed,
        };
        let d = |s: &str| s.parse::<NaiveDate>().unwrap();
        assert_eq!(fixed.next(d("2027-02-01")), Some((d("2027-02-28"), false)));
        assert_eq!(
            Payday {
                day: 1,
                rule: Rule::Earlier
            }
            .next(d("2026-12-30")),
            Some((d("2026-12-31"), false))
        );
        assert_eq!(
            Payday {
                day: 8,
                rule: Rule::Later
            }
            .next(d("2027-05-01")),
            Some((d("2027-05-08"), false))
        );
        assert_eq!(
            Payday {
                day: 1,
                rule: Rule::Later
            }
            .next(d("2027-01-01")),
            Some((d("2027-01-04"), false))
        );
    }
    #[test]
    fn legacy_entries_are_independent_even_if_one_is_corrupt() {
        let mut data = Extras::default();
        data.merge(Legacy {
            payday: Some(r#"{"day":25,"rule":"earlier"}"#.into()),
            record: Some(r#"{"date":"bad","streak":2,"best":11}"#.into()),
        });
        assert_eq!(data.payday.unwrap().day, 25);
        assert!(data.record.is_none());
        let mut other = Extras::default();
        other.merge(Legacy {
            payday: Some("broken-json".into()),
            record: Some(r#"{"date":"2026-12-28","streak":2,"best":11}"#.into()),
        });
        assert!(other.payday.is_none());
        assert_eq!(other.record.unwrap().best, 11);
        let mut invalid = Extras::default();
        invalid.merge(Legacy {
            payday: Some(r#"{"day":32,"rule":"fixed"}"#.into()),
            record: Some(r#"{"date":"2026-12-28","streak":2,"best":1}"#.into()),
        });
        assert!(invalid.payday.is_none() && invalid.record.is_none());
    }
    #[test]
    fn import_preserves_native_choices() {
        let mut stored: Extras =
            serde_json::from_str(r#"{"payday":{"day":15,"rule":"fixed"}}"#).unwrap();
        let old = Legacy {
            payday: Some(r#"{"day":16,"rule":"later"}"#.into()),
            record: Some(r#"{"date":"2026-12-28","streak":1,"best":8}"#.into()),
        };
        stored.merge(old);
        assert_eq!(stored.payday.unwrap().day, 15);
        assert_eq!(stored.record.unwrap().best, 8);
    }
}

use std::sync::Mutex;
use tauri::Manager;
#[derive(Default)]
pub struct Store(Mutex<Option<Extras>>);
fn path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("preferences.json"))
}
pub fn get(app: &tauri::AppHandle) -> Result<Extras, String> {
    let store = app.state::<Store>();
    let mut guard = store.0.lock().map_err(|e| e.to_string())?;
    if let Some(value) = *guard {
        return Ok(value);
    }
    let data = match std::fs::read(path(app)?) {
        Ok(bytes) => serde_json::from_slice::<Extras>(&bytes)
            .map_err(|e| format!("无法读取发薪与罚球设置：{e}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Extras::default(),
        Err(e) => return Err(e.to_string()),
    };
    if data.payday.is_some_and(|p| p.day > 31) {
        return Err("发薪日超出范围".into());
    }
    *guard = Some(data);
    Ok(data)
}
pub fn update(app: &tauri::AppHandle, change: impl FnOnce(&mut Extras)) -> Result<Extras, String> {
    get(app)?;
    let store = app.state::<Store>();
    let mut guard = store.0.lock().map_err(|e| e.to_string())?;
    let mut data = guard.unwrap_or_default();
    change(&mut data);
    if *guard == Some(data) {
        return Ok(data);
    }
    crate::storage::save(
        &path(app)?,
        &serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    *guard = Some(data);
    Ok(data)
}
pub fn import(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    if app.get_webview_window("migration").is_some() {
        return Err("正在导入，请稍候".into());
    }
    let window = WebviewWindowBuilder::new(
        app,
        "migration",
        WebviewUrl::App("index.html?view=migrate".into()),
    )
    .visible(false)
    .focused(false)
    .skip_taskbar(true)
    .build()
    .map_err(|e| format!("无法启动导入窗口：{e}"))?;
    // A completed import must never time out a subsequent request with the same label.
    let (tx, rx) = std::sync::mpsc::channel();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            let _ = tx.send(());
        }
    });
    let handle = app.clone();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
            rx.recv_timeout(std::time::Duration::from_secs(15))
        {
            let _ = window.destroy();
            crate::dashboard::notify(&handle, "旧版数据导入超时".into());
        }
    });
    Ok(())
}
#[tauri::command]
pub async fn import_preferences(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    legacy: Legacy,
) -> Result<(), String> {
    if window.label() != "migration" {
        return Err("仅允许从旧版数据窗口导入".into());
    }
    let mut message = String::new();
    if let Err(e) = update(&app, |current| message = current.merge(legacy)) {
        message = e;
    }
    crate::dashboard::notify(&app, message);
    window.destroy().map_err(|e| e.to_string())
}
