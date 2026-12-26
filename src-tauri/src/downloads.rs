//! In-app download manager: pause, resume, retry and SHA-256 checks.
//!
//! Every run of a download has a generation number. Pausing or cancelling bumps it, and a
//! worker writes to disk only while holding the lock with a matching generation, so a
//! slow, outdated worker can never touch a file that a newer run owns.
use crate::github::{self, AppError};
use reqwest::{header, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Downloading,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

/// What the app may do with a finished file. Scripts and unknown types are only revealed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Install,
    Run,
    Open,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub name: String,
    pub url: String,
    pub size: u64,
    pub received: u64,
    pub speed: u64,
    pub state: State,
    pub error: Option<String>,
    pub path: PathBuf,
    pub sha256: Option<String>,
    pub verified: bool,
    pub action: Action,
    #[serde(default)]
    pub missing: bool,
    #[serde(skip)]
    generation: u64,
}

impl Item {
    fn part(&self) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(format!(".{}.part", self.id));
        name.into()
    }
}

#[derive(Default)]
pub struct Downloads(Mutex<Vec<Item>>);

fn lock(app: &AppHandle) -> MutexGuard<'_, Vec<Item>> {
    app.state::<Downloads>().inner().0.lock().unwrap_or_else(|e| e.into_inner())
}

fn fail(message: impl Into<String>) -> AppError {
    AppError::new("io", message)
}

fn disk(e: io::Error) -> AppError {
    fail(format!("File error: {e}"))
}

fn store(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_local_data_dir().ok()?;
    fs::create_dir_all(&dir).ok()?;
    Some(dir.join("downloads.json"))
}

/// Call with the list locked so saves can't overtake each other.
fn save(app: &AppHandle, items: &[Item]) {
    if let (Some(file), Ok(text)) = (store(app), serde_json::to_string(items)) {
        let _ = fs::write(file, text);
    }
}

fn emit(app: &AppHandle, items: &[Item]) {
    let _ = app.emit("downloads", items);
}

/// Restores the list at startup. Interrupted downloads come back paused.
pub fn load(app: &AppHandle) {
    let Some(text) = store(app).and_then(|f| fs::read_to_string(f).ok()) else { return };
    let mut items: Vec<Item> = serde_json::from_str(&text).unwrap_or_default();
    for item in &mut items {
        item.speed = 0;
        if item.state == State::Downloading {
            item.state = State::Paused;
        }
        if matches!(item.state, State::Paused | State::Failed) {
            item.received = fs::metadata(item.part()).map(|m| m.len()).unwrap_or(0);
        }
    }
    *lock(app) = items;
}

pub fn list(app: &AppHandle) -> Vec<Item> {
    let mut items = lock(app).clone();
    for item in &mut items {
        item.missing = item.state == State::Completed && !item.path.is_file();
    }
    items
}

/// Keeps a release asset name safe to use as a Windows file name.
fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']);
    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    match cleaned {
        "" => "download".into(),
        n if reserved => format!("_{n}"),
        n => n.into(),
    }
}

fn action_for(name: &str) -> Action {
    let lower = name.to_ascii_lowercase();
    match lower.rsplit_once('.').map(|(_, ext)| ext) {
        Some("msi" | "msix" | "msixbundle" | "appx" | "appxbundle") => Action::Install,
        Some("exe") if lower.contains("setup") || lower.contains("install") => Action::Install,
        Some("exe") => Action::Run,
        Some("zip" | "7z" | "rar" | "txt" | "md" | "pdf") => Action::Open,
        _ => Action::None,
    }
}

/// `app.exe`, then `app (1).exe`, and so on, skipping names already claimed.
fn free_path(dir: &Path, name: &str, claimed: &[PathBuf]) -> PathBuf {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    let mut path = dir.join(name);
    let mut n = 1;
    while path.exists() || claimed.contains(&path) {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    path
}

pub fn start(app: &AppHandle, url: String, name: String, size: u64, sha256: Option<String>) -> Result<(), AppError> {
    if !url.starts_with("https://github.com/") {
        return Err(AppError::new("invalid", "Only GitHub release files can be downloaded."));
    }
    let dir = app.path().download_dir().map_err(|_| fail("Couldn't find your Downloads folder."))?;
    fs::create_dir_all(&dir).map_err(disk)?;

    let mut items = lock(app);
    if items.iter().any(|i| i.url == url && matches!(i.state, State::Downloading | State::Paused)) {
        return Ok(()); // already in the list
    }
    let name = safe_name(&name);
    let claimed: Vec<PathBuf> = items.iter().map(|i| i.path.clone()).collect();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let id = items.iter().map(|i| i.id + 1).max().unwrap_or(0).max(now);
    let path = free_path(&dir, &name, &claimed);
    items.insert(0, Item {
        id, url, size, sha256, path,
        action: action_for(&name),
        name,
        received: 0, speed: 0, state: State::Downloading, error: None,
        verified: false, missing: false, generation: 0,
    });
    save(app, &items);
    emit(app, &items);
    spawn(app.clone(), id, 0);
    Ok(())
}

/// Changes one item, then saves and announces the list.
fn change(app: &AppHandle, id: u64, edit: impl FnOnce(&mut Item)) -> Result<(), AppError> {
    let mut items = lock(app);
    let item = items.iter_mut().find(|i| i.id == id).ok_or_else(|| fail("That download no longer exists."))?;
    edit(item);
    save(app, &items);
    emit(app, &items);
    Ok(())
}

pub fn pause(app: &AppHandle, id: u64) -> Result<(), AppError> {
    change(app, id, |i| {
        if i.state == State::Downloading {
            i.generation += 1;
            i.state = State::Paused;
            i.speed = 0;
        }
    })
}

/// Also used for retry: continues from the partial file when there is one.
pub fn resume(app: &AppHandle, id: u64) -> Result<(), AppError> {
    let mut run = None;
    change(app, id, |i| {
        if matches!(i.state, State::Paused | State::Failed | State::Cancelled) {
            i.generation += 1;
            i.state = State::Downloading;
            i.error = None;
            i.received = fs::metadata(i.part()).map(|m| m.len()).unwrap_or(0);
            run = Some(i.generation);
        }
    })?;
    if let Some(generation) = run {
        spawn(app.clone(), id, generation);
    }
    Ok(())
}

pub fn cancel(app: &AppHandle, id: u64) -> Result<(), AppError> {
    change(app, id, |i| {
        if i.state != State::Completed {
            i.generation += 1;
            i.state = State::Cancelled;
            (i.received, i.speed, i.error) = (0, 0, None);
            let _ = fs::remove_file(i.part());
        }
    })
}

/// Drops list entries. Finished files stay on disk; partial files are deleted.
fn forget(app: &AppHandle, drop: impl Fn(&Item) -> bool) {
    let mut items = lock(app);
    items.retain(|i| {
        let gone = drop(i);
        if gone && i.state != State::Completed {
            let _ = fs::remove_file(i.part());
        }
        !gone
    });
    save(app, &items);
    emit(app, &items);
}

pub fn remove(app: &AppHandle, id: u64) {
    forget(app, |i| i.id == id);
}

pub fn clear_completed(app: &AppHandle) {
    forget(app, |i| i.state == State::Completed);
}

fn finished(app: &AppHandle, id: u64) -> Result<Item, AppError> {
    let item = lock(app).iter().find(|i| i.id == id && i.state == State::Completed).cloned();
    let item = item.ok_or_else(|| fail("That download isn't finished."))?;
    if item.path.is_file() {
        Ok(item)
    } else {
        Err(fail("The file was moved or deleted."))
    }
}

pub fn open_file(app: &AppHandle, id: u64) -> Result<(), AppError> {
    let item = finished(app, id)?;
    if item.action == Action::None {
        return Err(fail("Use Show in folder for this file type."));
    }
    open::that_detached(&item.path).map_err(|_| fail("Windows couldn't open this file."))
}

pub fn reveal(app: &AppHandle, id: u64) -> Result<(), AppError> {
    let item = finished(app, id)?;
    #[cfg(windows)]
    let result = select_in_explorer(&item.path);
    #[cfg(not(windows))]
    let result = open::that_detached(item.path.parent().unwrap_or(&item.path));
    result.map_err(|_| fail("Couldn't open the folder."))
}

/// Asks the running Explorer to show the file, which is much quicker than starting explorer.exe.
#[cfg(windows)]
fn select_in_explorer(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: `wide` is NUL-terminated; the item list is checked for null and freed once.
    unsafe {
        let item = ILCreateFromPathW(wide.as_ptr());
        if item.is_null() {
            return Err(io::Error::last_os_error());
        }
        let status = SHOpenFolderAndSelectItems(item, 0, std::ptr::null(), 0);
        ILFree(item);
        if status < 0 {
            return Err(io::Error::from_raw_os_error(status));
        }
    }
    Ok(())
}

/// Tags the file as coming from the internet, as browsers do, so SmartScreen still checks it.
fn mark_downloaded(path: &Path, url: &str) {
    if cfg!(windows) {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = fs::write(stream, format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={url}\r\n"));
    }
}

fn hash(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hasher)?;
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Runs `edit` only if this worker is still the current one.
fn if_current<T>(app: &AppHandle, id: u64, generation: u64, edit: impl FnOnce(&mut Item, &[PathBuf]) -> T) -> Option<T> {
    let mut items = lock(app);
    let claimed: Vec<PathBuf> = items.iter().filter(|i| i.id != id).map(|i| i.path.clone()).collect();
    let item = items.iter_mut().find(|i| i.id == id && i.generation == generation && i.state == State::Downloading)?;
    Some(edit(item, &claimed))
}

fn spawn(app: AppHandle, id: u64, generation: u64) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = transfer(&app, id, generation).await {
            let failed = if_current(&app, id, generation, |i, _| {
                i.state = State::Failed;
                i.error = Some(e.message);
                i.speed = 0;
            });
            if failed.is_some() {
                let items = lock(&app);
                save(&app, &items);
                emit(&app, &items);
            }
        }
    });
}

/// The start offset of a `Content-Range: bytes 100-199/200` header.
fn range_start(value: &str) -> Option<u64> {
    value.strip_prefix("bytes ")?.split('-').next()?.parse().ok()
}

async fn transfer(app: &AppHandle, id: u64, generation: u64) -> Result<(), AppError> {
    let Some((url, part, size)) = if_current(app, id, generation, |i, _| (i.url.clone(), i.part(), i.size)) else {
        return Ok(());
    };
    let offline = |_| AppError::new("network", "Connection lost. Retry to continue.");
    let have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let complete = size > 0 && have == size;

    if !complete {
        let client = github::client(&app.package_info().version.to_string())?;
        let mut request = client.get(&url);
        if have > 0 && have < size {
            request = request.header(header::RANGE, format!("bytes={have}-"));
        }
        let mut res = request.send().await.map_err(offline)?;
        let resumed = res.status() == StatusCode::PARTIAL_CONTENT
            && res.headers().get(header::CONTENT_RANGE).and_then(|v| v.to_str().ok()).and_then(range_start) == Some(have);
        if !resumed && res.status() != StatusCode::OK {
            return Err(AppError::new("server", format!("Download failed (HTTP {}).", res.status().as_u16())));
        }

        // Open (and possibly truncate) only while this worker still owns the file.
        let opened = if_current(app, id, generation, |i, _| {
            i.received = if resumed { have } else { 0 };
            OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part)
        });
        let Some(file) = opened else { return Ok(()) };
        let mut file = file.map_err(disk)?;

        let (mut tick, mut bytes) = (Instant::now(), 0u64);
        while let Some(chunk) = res.chunk().await.map_err(offline)? {
            let elapsed = tick.elapsed().as_secs_f64();
            let report = elapsed >= 0.25;
            bytes += chunk.len() as u64;
            let written = if_current(app, id, generation, |i, _| {
                file.write_all(&chunk)?;
                i.received += chunk.len() as u64;
                if report {
                    i.speed = (bytes as f64 / elapsed) as u64;
                }
                Ok::<_, io::Error>(())
            });
            let Some(written) = written else { return Ok(()) };
            written.map_err(disk)?;
            if report {
                (tick, bytes) = (Instant::now(), 0);
                emit(app, &lock(app));
            }
        }
    }

    let got = fs::metadata(&part).map(|m| m.len()).map_err(disk)?;
    if size > 0 && got != size {
        if got > size {
            let _ = fs::remove_file(&part);
        }
        return Err(AppError::new("network", "The download is incomplete. Retry to continue."));
    }

    let expected = if_current(app, id, generation, |i, _| {
        i.speed = 0;
        i.sha256.clone()
    });
    let Some(expected) = expected else { return Ok(()) };
    if let Some(want) = &expected {
        let file = part.clone();
        let actual = tauri::async_runtime::spawn_blocking(move || hash(&file))
            .await
            .map_err(|_| fail("Couldn't verify the file."))?
            .map_err(disk)?;
        if !actual.eq_ignore_ascii_case(want) {
            if_current(app, id, generation, |_, _| fs::remove_file(&part));
            return Err(AppError::new("server", "SHA-256 check failed, so the file was deleted."));
        }
    }

    let done = if_current(app, id, generation, |i, claimed| {
        if i.path.exists() {
            // Something else took the name while we were downloading.
            let dir = i.path.parent().map(Path::to_path_buf).unwrap_or_default();
            i.path = free_path(&dir, &i.name, claimed);
        }
        fs::rename(&part, &i.path)?;
        mark_downloaded(&i.path, &i.url);
        i.state = State::Completed;
        i.received = got;
        i.size = got;
        i.verified = expected.is_some();
        Ok::<_, io::Error>(())
    });
    if let Some(result) = done {
        result.map_err(disk)?;
        let items = lock(app);
        save(app, &items);
        emit(app, &items);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_escape_the_downloads_folder() {
        assert_eq!(safe_name("..\\..\\evil.exe"), ".._.._evil.exe");
        assert_eq!(safe_name("a/b:c.zip"), "a_b_c.zip");
        assert_eq!(safe_name("nul.txt"), "_nul.txt");
        assert_eq!(safe_name(".."), "download");
    }

    #[test]
    fn scripts_are_never_launched() {
        assert_eq!(action_for("App-Setup.exe"), Action::Install);
        assert_eq!(action_for("app.exe"), Action::Run);
        for script in ["run.bat", "x.ps1", "x.cmd", "x.js", "x.vbs", "noext"] {
            assert_eq!(action_for(script), Action::None, "{script}");
        }
    }

    #[test]
    fn existing_and_claimed_names_are_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("fetchup-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.exe"), "x").unwrap();
        assert_eq!(free_path(&dir, "a.exe", &[dir.join("a (1).exe")]), dir.join("a (2).exe"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_the_resume_offset() {
        assert_eq!(range_start("bytes 100-199/200"), Some(100));
        assert_eq!(range_start("junk"), None);
    }
}
