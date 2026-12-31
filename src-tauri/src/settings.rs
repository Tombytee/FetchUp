//! The user's preferences, kept in the app's local data folder.
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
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
    /// Put a copied repository link into the box when the app opens.
    pub auto_paste: bool,
    /// Where new downloads go; `None` means `Downloads\FetchUp`.
    pub download_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { auto_check: true, interval_hours: 6, last_checked: None, auto_paste: true, download_dir: None }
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

/// The folder new downloads go to: the user's choice, else `Downloads\FetchUp`.
pub fn download_dir(app: &AppHandle) -> Option<PathBuf> {
    load(app).download_dir.or_else(|| Some(app.path().download_dir().ok()?.join("FetchUp")))
}

/// Proves a folder accepts new files, by creating one and removing it again.
pub fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".fetchup-{}.tmp", std::process::id()));
    let ok = dir.is_absolute() && fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    if ok {
        let _ = fs::remove_file(probe);
    }
    ok
}

/// Writes beside the file, then swaps it in, so a crash can't leave it half written.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let temp = path.with_extension("tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, path)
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
    write_atomic(&file, &text).map_err(|e| e.to_string())?;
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

    #[test]
    fn settings_from_older_versions_gain_the_new_defaults() {
        let old = parse(r#"{"auto_check":false,"interval_hours":24,"last_checked":5}"#);
        assert!(old.auto_paste && old.download_dir.is_none());
        assert_eq!((old.auto_check, old.interval_hours), (false, 24));
    }

    #[test]
    fn saving_replaces_the_file_and_folders_are_checked() {
        let dir = std::env::temp_dir().join(format!("fetchup-settings-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("x.json");
        write_atomic(&file, "one").unwrap();
        write_atomic(&file, "two").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "two");
        assert!(writable(&dir));
        assert!(!writable(&dir.join("missing")));
        assert!(!writable(Path::new("relative")));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1); // no probe or temp files left
        fs::remove_dir_all(dir).unwrap();
    }
}
