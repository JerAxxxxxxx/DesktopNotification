use crate::model::Saved;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

fn load(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
pub fn load_settings(path: &Path) -> io::Result<(Saved, Option<String>)> {
    let Some(data) = load(path)? else {
        return Ok((Saved::default(), None));
    };
    let bytes = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data);
    let decoded = serde_json::from_slice::<Saved>(bytes).and_then(|saved| {
        saved
            .settings
            .schedule()
            .map_err(serde::de::Error::custom)?;
        Ok(saved)
    });
    match decoded {
        Ok(saved) => Ok((saved, None)),
        Err(error) => {
            let backup = path.with_extension(format!(
                "invalid-{}.json",
                chrono::Local::now().format("%Y%m%d-%H%M%S-%f")
            ));
            fs::rename(path, backup)?;
            Ok((
                Saved::default(),
                Some(format!("原设置无法读取，已备份并恢复默认设置：{error}")),
            ))
        }
    }
}

pub fn save(path: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(content.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> std::path::PathBuf {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("offwork-test-{}-{id}", std::process::id()))
    }
    #[test]
    fn settings_survive_write_read_and_replacement() {
        let directory = fixture();
        let path = directory.join("settings.json");
        save(&path, "{\"paused\":true}").unwrap();
        assert_eq!(
            load(&path).unwrap().as_deref(),
            Some(b"{\"paused\":true}".as_slice())
        );
        save(&path, "{\"paused\":false}").unwrap();
        assert_eq!(
            load(&path).unwrap().as_deref(),
            Some(b"{\"paused\":false}".as_slice())
        );
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&directory).unwrap();
    }
    #[test]
    fn first_launch_and_saved_preferences_use_their_own_schedule() {
        let path = fixture().join("settings.json");
        let (new, warning) = load_settings(&path).unwrap();
        assert!(warning.is_none());
        assert_eq!(new.settings.start_time, "18:30");
        assert_eq!(new.settings.end_time, "23:00");
        assert_eq!(new.settings.sedentary_minutes, 45);

        save(
            &path,
            r#"{"settings":{"startTime":"18:00","endTime":"23:59","sedentaryMinutes":0}}"#,
        )
        .unwrap();
        let (old, warning) = load_settings(&path).unwrap();
        assert!(warning.is_none());
        assert_eq!(old.settings.start_time, "18:00");
        assert_eq!(old.settings.end_time, "23:59");
        assert_eq!(old.settings.sedentary_minutes, 0);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn corrupt_bytes_are_backed_up_and_do_not_block_startup() {
        let dir = fixture();
        fs::create_dir(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, [0xff, 0xfe, 0]).unwrap();
        let (saved, warning) = load_settings(&path).unwrap();
        assert_eq!(saved.settings.start_time, "18:30");
        assert!(warning.is_some());
        assert!(!path.exists());
        let backup = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
        assert_eq!(fs::read(&backup).unwrap(), [0xff, 0xfe, 0]);
        fs::remove_file(backup).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn windows_utf8_bom_preserves_custom_settings() {
        let dir = fixture();
        let path = dir.join("settings.json");
        save(&path, "\u{feff}{\"settings\":{\"startTime\":\"17:45\"}}").unwrap();
        let (saved, warning) = load_settings(&path).unwrap();
        assert_eq!(saved.settings.start_time, "17:45");
        assert!(warning.is_none());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn missing_settings_return_none_but_read_errors_propagate() {
        let directory = fixture();
        assert!(load(&directory.join("missing.json")).unwrap().is_none());
        fs::create_dir_all(&directory).unwrap();
        assert!(load(&directory).is_err());
        fs::remove_dir(&directory).unwrap();
    }
    #[test]
    fn invalid_destination_reports_write_failure() {
        let directory = fixture();
        fs::create_dir_all(&directory).unwrap();
        let blocker = directory.join("file");
        fs::write(&blocker, "blocker").unwrap();
        assert!(save(&blocker.join("settings.json"), "{}").is_err());
        fs::remove_file(&blocker).unwrap();
        fs::remove_dir(&directory).unwrap();
    }
}
