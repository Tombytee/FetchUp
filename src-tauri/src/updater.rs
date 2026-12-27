//! Self-update from the official repo.
//! CI publishes `latest.json` beside each release, so checks use no API quota.
use crate::github::{self, AppError};
use crate::settings;
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::PathBuf, process::Command};
use tauri::{AppHandle, Emitter, Manager};

const BASE: &str = "https://github.com/Tombytee/FetchUp/releases";

#[derive(Debug, Deserialize)]
struct Manifest {
    version: String,
    tag: String,
    installer: File,
    portable: File,
}

#[derive(Debug, Deserialize)]
struct File {
    name: String,
    sha256: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    /// idle | checking | downloading | ready | current | error
    pub state: &'static str,
    pub version: Option<String>,
    pub percent: u8,
    pub message: Option<String>,
}

#[derive(Default)]
pub struct Updater {
    status: std::sync::Mutex<Status>,
    ready: std::sync::Mutex<Option<(PathBuf, String, String)>>, // file, version, sha256
    busy: once::Flag,
}

/// Tiny "only one check at a time" flag.
mod once {
    use std::sync::atomic::{AtomicBool, Ordering};
    #[derive(Default)]
    pub struct Flag(AtomicBool);
    impl Flag {
        pub fn take(&self) -> bool {
            !self.0.swap(true, Ordering::SeqCst)
        }
        pub fn release(&self) {
            self.0.store(false, Ordering::SeqCst)
        }
    }
}

pub fn status(app: &AppHandle) -> Status {
    let s = app.state::<Updater>().status.lock().unwrap().clone();
    if s.state.is_empty() { Status { state: "idle", ..s } } else { s }
}

fn publish(app: &AppHandle, state: &'static str, version: Option<String>, percent: u8, message: Option<String>) {
    let next = Status { state, version, percent, message };
    *app.state::<Updater>().status.lock().unwrap() = next.clone();
    let _ = app.emit("update-status", next);
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    let dir = app.path().app_local_data_dir().map_err(|e| AppError::new("io", e.to_string()))?;
    fs::create_dir_all(&dir).map_err(io)?;
    Ok(dir)
}

fn io(e: std::io::Error) -> AppError {
    AppError::new("io", format!("File error: {e}"))
}

/// The NSIS installer leaves `uninstall.exe` beside the app; portable copies don't.
fn is_installed() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("uninstall.exe").exists()))
        .unwrap_or(false)
}

fn is_newer(candidate: &str, current: &Version) -> bool {
    Version::parse(candidate).map(|v| v > *current).unwrap_or(false)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn file_hash(path: &std::path::Path) -> Option<String> {
    let mut hasher = Sha256::new();
    std::io::copy(&mut fs::File::open(path).ok()?, &mut hasher).ok()?;
    Some(hex(&hasher.finalize()))
}

/// Safe to call any time; runs in the background and never blocks the UI.
pub async fn check(app: AppHandle) {
    let updater = app.state::<Updater>();
    if !updater.busy.take() {
        return;
    }
    let outcome = run_check(&app).await;
    if let Err(e) = outcome {
        // A failed re-check must not hide an update that is already downloaded.
        let ready = updater.ready.lock().unwrap().as_ref().map(|r| r.1.clone());
        match ready {
            Some(version) => publish(&app, "ready", Some(version), 100, None),
            None => publish(&app, "error", None, 0, Some(e.message)),
        }
    }
    updater.busy.release();
}

/// The server answered, so this counts as a completed check.
fn record_check(app: &AppHandle) {
    let _ = settings::update(app, |s| s.last_checked = Some(settings::now()));
}

async fn run_check(app: &AppHandle) -> Result<(), AppError> {
    let current = app.package_info().version.clone();
    let previous = status(app);
    if previous.state != "ready" {
        publish(app, "checking", None, 0, None);
    }
    let client = github::client(&current.to_string())?;
    let offline = || AppError::new("network", "Couldn't check for updates. Will retry later.");

    let res = client.get(format!("{BASE}/latest/download/latest.json")).send().await.map_err(|_| offline())?;
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        record_check(app);
        publish(app, "current", None, 0, None); // nothing published yet
        return Ok(());
    }
    let manifest: Manifest = res.error_for_status().map_err(|_| offline())?.json().await.map_err(|_| offline())?;

    record_check(app);

    if !is_newer(&manifest.version, &current) {
        publish(app, "current", None, 0, None);
        return Ok(());
    }
    let file = if is_installed() { &manifest.installer } else { &manifest.portable };
    if file.name.contains(['/', '\\']) || file.name.contains("..") {
        return Err(AppError::new("server", "The update manifest is invalid."));
    }

    let dir = data_dir(app)?.join("updates");
    fs::create_dir_all(&dir).map_err(io)?;
    let target = dir.join(&file.name);
    let version = Some(manifest.version.clone());

    if file_hash(&target).as_deref() != Some(file.sha256.as_str()) {
        publish(app, "downloading", version.clone(), 0, None);
        // Pin to the manifest's tag so a newer release mid-download can't mismatch.
        let url = format!("{BASE}/download/{}/{}", manifest.tag, file.name);
        let mut res = client.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|_| offline())?;
        let total = res.content_length().unwrap_or(0);
        let part = target.with_extension("part");
        let mut out = fs::File::create(&part).map_err(io)?;
        let mut hasher = Sha256::new();
        let (mut done, mut shown) = (0u64, 0u8);
        while let Some(chunk) = res.chunk().await.map_err(|_| offline())? {
            out.write_all(&chunk).map_err(io)?;
            hasher.update(&chunk);
            done += chunk.len() as u64;
            let percent = (done * 100).checked_div(total).unwrap_or(0).min(100) as u8;
            if percent != shown {
                shown = percent;
                publish(app, "downloading", version.clone(), percent, None);
            }
        }
        drop(out);
        if hex(&hasher.finalize()) != file.sha256 {
            let _ = fs::remove_file(&part);
            return Err(AppError::new("server", "The downloaded update failed its integrity check."));
        }
        fs::rename(&part, &target).map_err(io)?;
    }

    *app.state::<Updater>().ready.lock().unwrap() = Some((target, manifest.version.clone(), file.sha256.clone()));
    publish(app, "ready", version, 100, None);
    Ok(())
}

pub fn install(app: &AppHandle) -> Result<(), AppError> {
    let (file, version, sha) = app
        .state::<Updater>()
        .ready
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| AppError::new("io", "No update is ready yet."))?;
    if file_hash(&file).as_deref() != Some(sha.as_str()) {
        return Err(AppError::new("io", "The update file changed. Check for updates again."));
    }
    let marker = data_dir(app)?.join("pending-update");
    fs::write(&marker, &version).map_err(io)?;

    let result = if is_installed() {
        // /P passive, /R relaunch, /UPDATE keep shortcuts (Tauri NSIS flags).
        Command::new(&file).args(["/P", "/R", "/UPDATE"]).spawn().map(|_| ()).map_err(io)
    } else {
        swap_portable(&file)
    };
    match result {
        Ok(()) => {
            app.exit(0);
            Ok(())
        }
        Err(e) => {
            let _ = fs::remove_file(marker);
            Err(e)
        }
    }
}

/// Windows lets a running exe be renamed, so swap in place and relaunch.
fn swap_portable(new_file: &std::path::Path) -> Result<(), AppError> {
    let exe = std::env::current_exe().map_err(io)?;
    let old = exe.with_extension("old");
    let _ = fs::remove_file(&old);
    fs::rename(&exe, &old).map_err(|_| {
        AppError::new("io", "Can't replace the app here. Move FetchUp to a folder you can write to.")
    })?;
    let swapped = fs::copy(new_file, &exe).and_then(|_| Command::new(&exe).spawn());
    if let Err(e) = swapped {
        let _ = fs::remove_file(&exe);
        fs::rename(&old, &exe).map_err(io)?;
        return Err(io(e));
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Outcome {
    pub ok: bool,
    pub version: String,
}

/// Run once per launch: report the last update's result and tidy leftovers.
pub fn take_outcome(app: &AppHandle) -> Option<Outcome> {
    let dir = data_dir(app).ok()?;
    let marker = dir.join("pending-update");
    let wanted = fs::read_to_string(&marker).ok()?;
    let _ = fs::remove_file(marker);
    let current = app.package_info().version.clone();
    let ok = !is_newer(wanted.trim(), &current);
    if ok {
        let _ = fs::remove_dir_all(dir.join("updates"));
    }
    Some(Outcome { ok, version: current.to_string() })
}

/// The old portable exe can still be locked briefly after relaunch, so retry.
pub fn remove_old_portable() {
    let Ok(exe) = std::env::current_exe() else { return };
    let old = exe.with_extension("old");
    std::thread::spawn(move || {
        for _ in 0..20 {
            if !old.exists() || fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

/// True for a FetchUp installer or portable exe of the running version or an older one.
fn is_spent_installer(name: &str, current: &Version) -> bool {
    name.strip_prefix("FetchUp-")
        .and_then(|n| n.strip_suffix("-Setup-x64.exe").or_else(|| n.strip_suffix("-Portable-x64.exe")))
        .and_then(|v| Version::parse(v).ok())
        .is_some_and(|v| v <= *current)
}

/// Deletes spent installers and returns how many could not be removed yet.
fn sweep(dir: &std::path::Path, current: &Version) -> usize {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| is_spent_installer(n, current)))
        .filter(|e| fs::remove_file(e.path()).is_err())
        .count()
}

/// Cleans FetchUp's own `updates` cache only, never the user's Downloads folder.
/// The installer that just relaunched the app can stay locked for a while, so retry.
pub fn remove_old_installers(app: &AppHandle) {
    let Ok(dir) = data_dir(app).map(|d| d.join("updates")) else { return };
    let current = app.package_info().version.clone();
    std::thread::spawn(move || {
        for _ in 0..30 {
            if sweep(&dir, &current) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_removes_only_spent_installers() {
        let dir = std::env::temp_dir().join(format!("fetchup-sweep-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let spent = ["FetchUp-0.9.0-Setup-x64.exe", "FetchUp-0.10.0-Portable-x64.exe"];
        let kept = ["FetchUp-0.11.0-Setup-x64.exe", "Other-0.1.0-Setup-x64.exe", "FetchUp-0.9.0-Setup-x64.part", "notes.txt"];
        for name in spent.iter().chain(&kept) {
            fs::write(dir.join(name), "x").unwrap();
        }
        assert_eq!(sweep(&dir, &Version::parse("0.10.0").unwrap()), 0);
        assert!(spent.iter().all(|n| !dir.join(n).exists()));
        assert!(kept.iter().all(|n| dir.join(n).exists()));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_strictly_newer_versions_update() {
        let current = Version::parse("0.1.9").unwrap();
        assert!(is_newer("0.1.10", &current));
        assert!(!is_newer("0.1.9", &current));
        assert!(!is_newer("0.1.8", &current));
        assert!(!is_newer("garbage", &current));
    }
}
