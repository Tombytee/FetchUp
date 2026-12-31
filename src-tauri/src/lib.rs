mod downloads;
mod github;
mod ranking;
mod settings;
mod system;
mod updater;

use github::AppError;
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
struct ReleaseView {
    tag: String,
    title: String,
    prerelease: bool,
    published: Option<String>,
    page: String,
    assets: Vec<ranking::RankedAsset>,
}

#[derive(Serialize)]
struct RepoResult {
    repo: String,
    release: ReleaseView,
    has_prerelease: bool,
}

#[tauri::command]
fn app_info(app: AppHandle) -> (String, system::SystemInfo) {
    (app.package_info().version.to_string(), system::detect())
}

#[tauri::command]
async fn lookup(app: AppHandle, input: String, prereleases: bool) -> Result<RepoResult, AppError> {
    let (owner, repo) = github::parse_repo(&input)?;
    let client = github::client(&app.package_info().version.to_string())?;
    // Ask for the latest release while the list loads, instead of one after the other.
    let latest = (!prereleases).then(|| {
        let (client, owner, repo) = (client.clone(), owner.clone(), repo.clone());
        tauri::async_runtime::spawn(async move { github::latest(&client, &owner, &repo).await })
    });
    let list = github::releases(&client, &owner, &repo).await?;
    let has_prerelease = list.iter().any(|r| r.prerelease);

    let stable = match latest {
        Some(task) => task.await.ok().flatten(),
        None => None,
    };
    let chosen = stable.or_else(|| {
        // Pre-releases wanted: simply the newest. Otherwise (no stable release, or /latest
        // failed): newest stable, else newest pre-release.
        let index = if prereleases { 0 } else { list.iter().position(|r| !r.prerelease).unwrap_or(0) };
        list.into_iter().nth(index)
    });
    let release = chosen.ok_or_else(|| AppError::new("no_releases", "This repository has no published releases yet."))?;

    Ok(RepoResult {
        repo: format!("{owner}/{repo}"),
        has_prerelease,
        release: ReleaseView {
            title: release.name.filter(|n| !n.is_empty()).unwrap_or_else(|| release.tag_name.clone()),
            tag: release.tag_name,
            prerelease: release.prerelease,
            published: release.published_at,
            page: release.html_url,
            assets: ranking::rank(&release.assets, &system::detect()),
        },
    })
}

/// Opening a browser, file or folder can take seconds (cold start, SmartScreen, sleeping
/// disk), so it runs off the UI thread, with COM ready as the Windows shell expects.
async fn in_background(job: impl FnOnce() -> Result<(), AppError> + Send + 'static) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        // SAFETY: initialises COM for this pool thread; repeat calls are harmless.
        unsafe {
            use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
            CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        }
        job()
    })
    .await
    .map_err(|_| AppError::new("io", "Couldn't complete that action."))?
}

/// The developer's profiles shown on the About page (src/developer.ts).
const PROFILE_LINKS: [&str; 4] = [
    "https://www.instagram.com/im.xubhh/",
    "https://www.threads.com/@tombytee",
    "https://x.com/Tombytee",
    "https://youtube.com/@tom-bytee?si=EruP5ilb7CCxVFnC",
];

/// GitHub pages, plus those exact profile addresses. Nothing else leaves the app.
fn may_open(url: &str) -> bool {
    url.starts_with("https://github.com/") || PROFILE_LINKS.contains(&url)
}

#[tauri::command]
async fn open_link(url: String) -> Result<(), AppError> {
    if !may_open(&url) {
        return Err(AppError::new("invalid", "That link can't be opened from FetchUp."));
    }
    in_background(move || open::that_detached(url).map_err(|_| AppError::new("io", "Couldn't open your browser."))).await
}

#[tauri::command]
fn download_start(app: AppHandle, url: String, name: String, size: u64, sha256: Option<String>) -> Result<(), AppError> {
    downloads::start(&app, url, name, size, sha256)
}

#[tauri::command]
fn download_list(app: AppHandle) -> Vec<downloads::Item> {
    downloads::list(&app)
}

#[tauri::command]
async fn download_action(app: AppHandle, id: u64, action: String) -> Result<(), AppError> {
    match action.as_str() {
        "open" => in_background(move || downloads::open_file(&app, id)).await,
        "reveal" => in_background(move || downloads::reveal(&app, id)).await,
        _ => change_download(&app, id, &action),
    }
}

fn change_download(app: &AppHandle, id: u64, action: &str) -> Result<(), AppError> {
    let app = app.clone();
    match action {
        "pause" => downloads::pause(&app, id),
        "resume" => downloads::resume(&app, id),
        "cancel" => downloads::cancel(&app, id),
        "remove" => {
            downloads::remove(&app, id);
            Ok(())
        }
        _ => Err(AppError::new("invalid", "Unknown download action.")),
    }
}

#[tauri::command]
fn download_clear_completed(app: AppHandle) {
    downloads::clear_completed(&app)
}

#[tauri::command]
fn read_clipboard() -> Result<String, AppError> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .map_err(|_| AppError::new("io", "There's no text on the clipboard."))
}

#[tauri::command]
fn copy_text(text: String) -> Result<(), AppError> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text))
        .map_err(|_| AppError::new("io", "Couldn't copy to the clipboard."))
}

#[tauri::command]
fn get_settings(app: AppHandle) -> settings::Settings {
    settings::load(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, auto_check: bool, interval_hours: u32) -> Result<settings::Settings, AppError> {
    if !settings::INTERVALS.contains(&interval_hours) {
        return Err(AppError::new("invalid", "Unsupported check frequency."));
    }
    settings::update(&app, |s| {
        s.auto_check = auto_check;
        s.interval_hours = interval_hours;
    })
    .map_err(|_| AppError::new("io", "Couldn't save your settings."))
}

fn change_settings(app: &AppHandle, change: impl FnOnce(&mut settings::Settings)) -> Result<settings::Settings, AppError> {
    settings::update(app, change).map_err(|_| AppError::new("io", "Couldn't save your settings."))
}

#[tauri::command]
fn set_auto_paste(app: AppHandle, on: bool) -> Result<settings::Settings, AppError> {
    change_settings(&app, |s| s.auto_paste = on)
}

#[tauri::command]
fn download_folder(app: AppHandle) -> String {
    settings::download_dir(&app).map(|d| d.display().to_string()).unwrap_or_default()
}

#[tauri::command]
fn reset_download_folder(app: AppHandle) -> Result<settings::Settings, AppError> {
    change_settings(&app, |s| s.download_dir = None)
}

/// Shows the Windows folder picker. `None` means the user closed it.
#[tauri::command]
async fn choose_download_folder(app: AppHandle, window: tauri::WebviewWindow) -> Result<Option<settings::Settings>, AppError> {
    let unusable = || AppError::new("io", "FetchUp can't save files in that folder. Choose another one.");
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file().set_parent(&window).set_title("Choose where FetchUp saves downloads");
        if let Some(current) = settings::download_dir(&app).filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(current);
        }
        let Some(picked) = dialog.blocking_pick_folder() else { return Ok(None) };
        let dir = picked.into_path().map_err(|_| unusable())?;
        if !settings::writable(&dir) {
            return Err(unusable());
        }
        change_settings(&app, |s| s.download_dir = Some(dir)).map(Some)
    })
    .await
    .map_err(|_| AppError::new("io", "Couldn't open the folder picker."))?
}

/// The window starts hidden and appears once the page has drawn, so there's no blank flash.
fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if !window.is_visible().unwrap_or(false) {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

#[tauri::command]
fn ready(app: AppHandle) {
    show_main(&app)
}

#[tauri::command]
fn update_status(app: AppHandle) -> updater::Status {
    updater::status(&app)
}

#[tauri::command]
async fn check_update(app: AppHandle) {
    updater::check(app).await
}

#[tauri::command]
fn install_update(app: AppHandle) -> Result<(), AppError> {
    updater::install(&app)
}

#[tauri::command]
fn update_outcome(app: AppHandle) -> Option<updater::Outcome> {
    updater::take_outcome(&app)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(updater::Updater::default())
        .manage(downloads::Downloads::default())
        .setup(|app| {
            updater::remove_old_portable();
            updater::remove_old_installers(app.handle());
            downloads::load(app.handle());
            // Safety net: show the window even if the page never says it is ready.
            let window_owner = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                show_main(&window_owner);
            });
            let handle = app.handle().clone();
            if settings::load(&handle).auto_check {
                tauri::async_runtime::spawn(updater::check(handle.clone()));
            }
            // Wake each minute so a changed frequency applies without a restart.
            std::thread::spawn(move || {
                let mut last = settings::now();
                loop {
                    std::thread::sleep(Duration::from_secs(60));
                    let every = u64::from(settings::load(&handle).interval_hours) * 3600;
                    if every > 0 && settings::now().saturating_sub(last) >= every {
                        last = settings::now();
                        tauri::async_runtime::spawn(updater::check(handle.clone()));
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info, lookup, open_link, read_clipboard, copy_text, get_settings, save_settings,
            update_status, check_update, install_update, update_outcome,
            download_start, download_list, download_action, download_clear_completed,
            set_auto_paste, download_folder, reset_download_folder, choose_download_folder, ready
        ])
        .run(tauri::generate_context!())
        .expect("failed to start FetchUp");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_about_link_can_be_opened() {
        let shown = include_str!("../../src/developer.ts");
        let links: Vec<&str> = shown.split('"').filter(|s| s.starts_with("https://") && !s.contains("i.ibb.co")).collect();
        assert!(links.len() >= 6);
        assert!(links.iter().all(|url| may_open(url)), "{links:?}");
        assert!(PROFILE_LINKS.iter().all(|url| links.contains(url)));
    }

    #[test]
    fn other_addresses_stay_blocked() {
        for url in ["https://example.com/", "http://github.com/a", "https://github.com.evil.test/", "https://x.com/someone", "file:///C:/x.exe"] {
            assert!(!may_open(url), "{url}");
        }
    }
}
