//! Update preferences, kept in the app's local data folder.
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::Mutex, time::{SystemTime, UNIX_EPOCH}};
use tauri::{AppHandle, Manager};

/// Hours between background checks; 0 turns them off.
pub const INTERVALS: [u32; 4] = [0, 1, 6, 24];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub auto_check: bool,
    pub interval_hours: u32,
    /// Unix seconds of the last successful check.
    pub last_checked: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { auto_check: true, interval_hours: 6, last_checked: None }
    }
}

static LOCK: Mutex<()> = Mutex::new(());

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_local_data_dir().ok()?;
    fs::create_dir_all(&dir).ok()?;
    Some(dir.join("settings.json"))
}

fn parse(text: &str) -> Settings {
    let mut s: Settings = serde_json::from_str(text).unwrap_or_default();
    if !INTERVALS.contains(&s.interval_hours) {
        s.interval_hours = Settings::default().interval_hours;
    }
    s
}

pub fn load(app: &AppHandle) -> Settings {
    path(app).and_then(|p| fs::read_to_string(p).ok()).map(|t| parse(&t)).unwrap_or_default()
}

/// Read, change and write under one lock so updates never overwrite each other.
pub fn update(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut settings = load(app);
    change(&mut settings);
    let file = path(app).ok_or("No data folder")?;
    let text = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
    fs::write(file, text).map_err(|e| e.to_string())?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_or_partial_files_fall_back_to_defaults() {
        assert_eq!(parse("garbage"), Settings::default());
        assert!(!parse(r#"{"auto_check":false}"#).auto_check);
        assert_eq!(parse(r#"{"interval_hours":999}"#).interval_hours, 6);
    }
}
