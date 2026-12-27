//! In-app download manager: parallel connections, pause, resume, retry and SHA-256 checks.
//!
//! Every run of a download has a generation number. Pausing or cancelling bumps it, and a
//! worker writes to disk only while holding the lock with a matching generation, so a
//! slow, outdated worker can never touch a file that a newer run owns.
use crate::github::{self, AppError};
use reqwest::{header, Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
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

/// Large files are split between this many connections at most.
const CONNECTIONS: u64 = 8;
/// ...but never into pieces smaller than this.
const MIN_PART: u64 = 4 << 20;

/// One slice of a file: bytes `start..end`, of which `start..next` are on disk.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Part {
    start: u64,
    next: u64,
    end: u64,
}

fn split(size: u64) -> Vec<Part> {
    let count = (size / MIN_PART).clamp(1, CONNECTIONS);
    (0..count)
        .map(|i| Part { start: size * i / count, next: size * i / count, end: size * (i + 1) / count })
        .collect()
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
    /// The last attempt did not match the published SHA-256.
    #[serde(default)]
    pub mismatch: bool,
    pub action: Action,
    #[serde(default)]
    pub missing: bool,
    /// Empty for single-connection downloads.
    #[serde(default)]
    parts: Vec<Part>,
    #[serde(skip)]
    generation: u64,
}

impl Item {
    fn part(&self) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(format!(".{}.part", self.id));
        name.into()
    }

    /// How much of the file is safely on disk.
    fn on_disk(&mut self) -> u64 {
        let length = fs::metadata(self.part()).map(|m| m.len()).unwrap_or(0);
        if self.parts.is_empty() {
            return length;
        }
        if length != self.size {
            self.parts.clear(); // the partial file is gone or damaged: start over
            return 0;
        }
        self.parts.iter().map(|p| p.next - p.start).sum()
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

/// Marks finished files that have since been moved or deleted.
fn current(items: &[Item]) -> Vec<Item> {
    let mut items = items.to_vec();
    for item in &mut items {
        item.missing = item.state == State::Completed && !item.path.is_file();
    }
    items
}

fn emit(app: &AppHandle, items: &[Item]) {
    let _ = app.emit("downloads", current(items));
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
            item.received = item.on_disk();
        }
    }
    *lock(app) = items;
}

pub fn list(app: &AppHandle) -> Vec<Item> {
    current(&lock(app))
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
        verified: false, mismatch: false, missing: false, parts: Vec::new(), generation: 0,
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
            i.mismatch = false;
            i.received = i.on_disk();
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
            i.parts.clear();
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

fn offline(_: reqwest::Error) -> AppError {
    AppError::new("network", "Connection lost. Retry to continue.")
}

/// Asks for the rest of one part. `None` means the server ignores ranges.
async fn request_part(client: &Client, url: &str, p: Part, size: u64) -> Result<Option<Response>, AppError> {
    let range = format!("bytes={}-{}", p.next, p.end - 1);
    let res = client.get(url).header(header::RANGE, range).send().await.map_err(offline)?;
    if res.status() == StatusCode::OK {
        return Ok(None);
    }
    let header = res.headers().get(header::CONTENT_RANGE).and_then(|v| v.to_str().ok()).unwrap_or("");
    let matches = range_start(header) == Some(p.next) && header.ends_with(&format!("/{size}"));
    if res.status() != StatusCode::PARTIAL_CONTENT || !matches {
        return Err(AppError::new("server", format!("Download failed (HTTP {}).", res.status().as_u16())));
    }
    Ok(Some(res))
}

#[derive(Clone)]
struct Job {
    app: AppHandle,
    id: u64,
    generation: u64,
    client: Client,
    url: String,
    path: PathBuf,
    size: u64,
}

impl Job {
    fn part(&self, k: usize) -> Option<Part> {
        if_current(&self.app, self.id, self.generation, |i, _| i.parts.get(k).copied()).flatten()
    }

    /// Writes one response into its slice. Returns early if paused or cancelled.
    async fn receive(&self, k: usize, mut res: Response) -> Result<(), AppError> {
        let Some(start) = self.part(k) else { return Ok(()) };
        let mut file = OpenOptions::new().write(true).open(&self.path).map_err(disk)?;
        file.seek(SeekFrom::Start(start.next)).map_err(disk)?;
        while let Some(chunk) = res.chunk().await.map_err(offline)? {
            let written = if_current(&self.app, self.id, self.generation, |i, _| {
                let p = &mut i.parts[k];
                let take = chunk.len().min((p.end - p.next) as usize);
                file.write_all(&chunk[..take])?;
                p.next += take as u64;
                i.received += take as u64;
                Ok::<_, io::Error>(p.next < p.end)
            });
            match written {
                Some(Ok(true)) => {}
                Some(Err(e)) => return Err(disk(e)),
                _ => return Ok(()),
            }
        }
        Ok(())
    }

    /// Finishes one part, reconnecting after drops. Gives up after four tries without progress.
    async fn fetch(&self, k: usize, mut first: Option<Response>) -> Result<(), AppError> {
        let mut tries = 0;
        loop {
            let Some(before) = self.part(k).filter(|p| p.next < p.end) else { return Ok(()) };
            let outcome = match first.take() {
                Some(res) => self.receive(k, res).await,
                None => match request_part(&self.client, &self.url, before, self.size).await {
                    Ok(Some(res)) => self.receive(k, res).await,
                    Ok(None) => Err(AppError::new("server", "The server stopped allowing partial downloads.")),
                    Err(e) => Err(e),
                },
            };
            let Some(after) = self.part(k).filter(|p| p.next < p.end) else { return outcome };
            tries = if after.next > before.next { 0 } else { tries + 1 };
            if tries >= 4 {
                return Err(outcome.err().unwrap_or_else(|| AppError::new("network", "Connection lost. Retry to continue.")));
            }
            let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(Duration::from_millis(400 * tries))).await;
        }
    }
}

/// Publishes progress and saves part positions while `busy` says work is running.
async fn report(job: &Job, busy: impl Fn() -> bool) {
    let (mut tick, mut last) = (Instant::now(), None);
    while busy() {
        let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(Duration::from_millis(100))).await;
        let elapsed = tick.elapsed().as_secs_f64();
        if elapsed < 0.3 {
            continue;
        }
        let alive = if_current(&job.app, job.id, job.generation, |i, _| {
            if let Some(last) = last {
                i.speed = (i.received.saturating_sub(last) as f64 / elapsed) as u64;
            }
            last = Some(i.received);
        });
        if alive.is_none() {
            return;
        }
        let items = lock(&job.app);
        save(&job.app, &items);
        emit(&job.app, &items);
        tick = Instant::now();
    }
}

/// Downloads all parts at once. `false` means the server can't do it, so use one stream.
async fn parallel(job: &Job) -> Result<bool, AppError> {
    let planned = if_current(&job.app, job.id, job.generation, |i, _| {
        if i.parts.is_empty() {
            i.parts = split(job.size);
            i.received = 0;
        }
        i.parts.clone()
    });
    let Some(parts) = planned else { return Ok(true) };
    {
        let items = lock(&job.app);
        save(&job.app, &items); // positions are on record before the file is sized
    }
    let file = OpenOptions::new().create(true).write(true).truncate(false).open(&job.path).map_err(disk)?;
    file.set_len(job.size).map_err(disk)?;
    drop(file);

    let pending: Vec<usize> = (0..parts.len()).filter(|&k| parts[k].next < parts[k].end).collect();
    let Some(&lead) = pending.first() else { return Ok(true) };
    // The first answer tells us whether ranges work before opening more connections.
    let Some(first) = request_part(&job.client, &job.url, parts[lead], job.size).await? else { return Ok(false) };

    let running = Arc::new(AtomicUsize::new(pending.len()));
    let mut first = Some(first);
    let workers: Vec<_> = pending
        .into_iter()
        .map(|k| {
            let (job, running, response) = (job.clone(), running.clone(), first.take());
            let task = tauri::async_runtime::spawn(async move {
                let result = job.fetch(k, response).await;
                running.fetch_sub(1, Ordering::SeqCst);
                result
            });
            (k, task)
        })
        .collect();
    report(job, || running.load(Ordering::SeqCst) > 0).await;
    let mut failed = Vec::new();
    for (k, task) in workers {
        if !matches!(task.await, Ok(Ok(()))) {
            failed.push(k);
        }
    }
    // A host that limits connections gets the leftovers one at a time.
    for k in failed {
        job.fetch(k, None).await?;
    }
    Ok(true)
}

/// One connection, continuing from the partial file when the server allows it.
async fn single(job: &Job) -> Result<(), AppError> {
    let have = fs::metadata(&job.path).map(|m| m.len()).unwrap_or(0);
    if job.size > 0 && have == job.size {
        return Ok(());
    }
    let mut request = job.client.get(&job.url);
    if have > 0 && have < job.size {
        request = request.header(header::RANGE, format!("bytes={have}-"));
    }
    let mut res = request.send().await.map_err(offline)?;
    let resumed = res.status() == StatusCode::PARTIAL_CONTENT
        && res.headers().get(header::CONTENT_RANGE).and_then(|v| v.to_str().ok()).and_then(range_start) == Some(have);
    if !resumed && res.status() != StatusCode::OK {
        return Err(AppError::new("server", format!("Download failed (HTTP {}).", res.status().as_u16())));
    }

    // Open (and possibly truncate) only while this worker still owns the file.
    let opened = if_current(&job.app, job.id, job.generation, |i, _| {
        i.received = if resumed { have } else { 0 };
        OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&job.path)
    });
    let Some(file) = opened else { return Ok(()) };
    let mut file = file.map_err(disk)?;

    let (mut tick, mut bytes) = (Instant::now(), 0u64);
    while let Some(chunk) = res.chunk().await.map_err(offline)? {
        let elapsed = tick.elapsed().as_secs_f64();
        let due = elapsed >= 0.25;
        bytes += chunk.len() as u64;
        let written = if_current(&job.app, job.id, job.generation, |i, _| {
            file.write_all(&chunk)?;
            i.received += chunk.len() as u64;
            if due {
                i.speed = (bytes as f64 / elapsed) as u64;
            }
            Ok::<_, io::Error>(())
        });
        let Some(written) = written else { return Ok(()) };
        written.map_err(disk)?;
        if due {
            (tick, bytes) = (Instant::now(), 0);
            emit(&job.app, &lock(&job.app));
        }
    }
    Ok(())
}

async fn transfer(app: &AppHandle, id: u64, generation: u64) -> Result<(), AppError> {
    let Some((url, part, size, resumable)) = if_current(app, id, generation, |i, _| {
        i.on_disk(); // drops part positions that no longer match the file
        (i.url.clone(), i.part(), i.size, !i.parts.is_empty())
    }) else {
        return Ok(());
    };
    let client = github::download_client(&app.package_info().version.to_string())?;
    let job = Job { app: app.clone(), id, generation, client, url, path: part.clone(), size };

    let fresh = fs::metadata(&part).map(|m| m.len()).unwrap_or(0) == 0;
    if resumable || (fresh && size >= 2 * MIN_PART) {
        if !parallel(&job).await? {
            if_current(app, id, generation, |i, _| {
                i.parts.clear();
                i.received = 0;
                let _ = fs::remove_file(&part);
            });
            single(&job).await?;
        }
    } else {
        single(&job).await?;
    }

    // Stop here if paused or cancelled; never accept a file with holes in it.
    let Some(whole) = if_current(app, id, generation, |i, _| i.parts.iter().all(|p| p.next >= p.end)) else {
        return Ok(());
    };
    if !whole {
        return Err(AppError::new("network", "The download is incomplete. Retry to continue."));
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
            if_current(app, id, generation, |i, _| {
                i.mismatch = true;
                i.received = 0;
                i.parts.clear();
                fs::remove_file(&part)
            });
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
    fn parts_cover_the_file_exactly() {
        for size in [8 << 20, (8 << 20) + 7, 1 << 30] {
            let parts = split(size);
            assert!(parts.len() >= 2 && parts.len() as u64 <= CONNECTIONS);
            assert_eq!((parts[0].start, parts.last().unwrap().end), (0, size));
            assert!(parts.windows(2).all(|w| w[0].end == w[1].start));
        }
    }

    #[test]
    fn reads_the_resume_offset() {
        assert_eq!(range_start("bytes 100-199/200"), Some(100));
        assert_eq!(range_start("junk"), None);
    }
}
