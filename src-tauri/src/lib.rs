mod github;
mod ranking;
mod system;
mod updater;

use github::AppError;
use serde::Serialize;
use std::time::Duration;
use tauri::AppHandle;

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
    let list = github::releases(&client, &owner, &repo).await?;
    let has_prerelease = list.iter().any(|r| r.prerelease);

    let chosen = if prereleases {
        list.into_iter().next()
    } else if let Some(stable) = github::latest(&client, &owner, &repo).await {
        Some(stable)
    } else {
        // No stable release (or /latest failed): newest stable, else newest pre-release.
        let index = list.iter().position(|r| !r.prerelease).unwrap_or(0);
        list.into_iter().nth(index)
    };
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

#[tauri::command]
fn open_link(url: String) -> Result<(), AppError> {
    if !url.starts_with("https://github.com/") {
        return Err(AppError::new("invalid", "Only GitHub links can be opened."));
    }
    open::that_detached(url).map_err(|_| AppError::new("io", "Couldn't open your browser."))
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
        .manage(updater::Updater::default())
        .setup(|app| {
            updater::remove_old_portable();
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(updater::check(handle.clone()));
            // Re-check every 6 hours while the app stays open.
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(6 * 60 * 60));
                tauri::async_runtime::spawn(updater::check(handle.clone()));
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info, lookup, open_link, update_status, check_update, install_update, update_outcome
        ])
        .run(tauri::generate_context!())
        .expect("failed to start FetchUp");
}
