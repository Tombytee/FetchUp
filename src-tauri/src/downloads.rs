//! In-app download manager: parallel connections, pause, resume, retry and SHA-256 checks.
//!
//! Every run of a download has a generation number. Pausing or cancelling bumps it, and a
//! worker writes to disk only while holding the lock with a matching generation, so a
//! slow, outdated worker can never touch a file that a newer run owns.
use crate::github::{self, AppError};
use crate::settings;
use reqwest::{header, Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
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

/// Large files are fetched over this many connections at most.
const CONNECTIONS: u64 = 16;
/// A file is first cut into pieces no smaller than this.
const MIN_PART: u64 = 2 << 20;
/// A free connection only takes over work if at least this much is left for each side.
const MIN_STEAL: u64 = 1 << 20;
/// Network data is gathered in memory and written to disk in blocks of this size...
const BUFFER: usize = 512 << 10;
/// ...or this often on slow links, so progress keeps moving.
const FLUSH_EVERY: Duration = Duration::from_millis(200);
/// Tries without any progress before a connection gives up (about 12 s of patience).
const ATTEMPTS: u32 = 6;

/// One slice of a file: bytes `start..end`, of which `start..next` are on disk.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Part {
    start: u64,
    next: u64,
    end: u64,
    /// A connection is working on it right now.
    #[serde(skip)]
    busy: bool,
}

fn split(size: u64) -> Vec<Part> {
    let count = (size / MIN_PART).clamp(1, CONNECTIONS);
    (0..count)
        .map(|i| Part { start: size * i / count, next: size * i / count, end: size * (i + 1) / count, busy: false })
        .collect()
}

/// Picks the next piece for a free connection: an idle one first, otherwise the back half
/// of whichever running piece has the most left. So no connection sits waiting for the
/// slowest one to finish.
fn claim(parts: &mut Vec<Part>) -> Option<usize> {
    if let Some(k) = parts.iter().position(|p| !p.busy && p.next < p.end) {
        parts[k].busy = true;
        return Some(k);
    }
    let k = (0..parts.len()).max_by_key(|&k| parts[k].end - parts[k].next)?;
    let left = parts[k].end - parts[k].next;
    if left < 2 * MIN_STEAL {
        return None;
    }
    let middle = parts[k].next + left / 2;
    let end = std::mem::replace(&mut parts[k].end, middle);
    parts.push(Part { start: middle, next: middle, end, busy: true });
    Some(parts.len() - 1)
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
        let _ = settings::write_atomic(&file, &text);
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
    let dir = settings::download_dir(app).ok_or_else(|| fail("Couldn't find your Downloads folder."))?;
    fs::create_dir_all(&dir).map_err(|_| fail("Your save folder isn't available. Choose another one in Settings."))?;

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
    let (mut file, mut block) = (File::open(path)?, vec![0; 1 << 20]);
    loop {
        let read = file.read(&mut block)?;
        if read == 0 {
            break;
        }
        hasher.update(&block[..read]);
    }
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

fn lost() -> AppError {
    AppError::new("network", "Connection lost. Retry to continue.")
}

/// Waits a little longer after each failed try: 0.5, 1, 2, then 4 seconds.
async fn back_off(tries: u32) {
    let wait = Duration::from_millis(500 << tries.saturating_sub(1).min(3));
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(wait)).await;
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
        // "busy" means too many connections or a server having a moment.
        let busy = matches!(res.status(), StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE);
        let kind = if busy { "busy" } else { "server" };
        return Err(AppError::new(kind, format!("Download failed (HTTP {}).", res.status().as_u16())));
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
    /// Where GitHub redirected to, so later requests skip that extra round trip.
    direct: Arc<Mutex<Option<String>>>,
    /// How many connections are at work right now.
    connections: Arc<AtomicUsize>,
    path: PathBuf,
    size: u64,
}

impl Job {
    /// False once this run has been paused, cancelled or replaced.
    fn alive(&self) -> bool {
        if_current(&self.app, self.id, self.generation, |_, _| ()).is_some()
    }

    fn part(&self, k: usize) -> Option<Part> {
        if_current(&self.app, self.id, self.generation, |i, _| i.parts.get(k).copied()).flatten()
    }

    fn claim(&self) -> Option<usize> {
        if_current(&self.app, self.id, self.generation, |i, _| claim(&mut i.parts)).flatten()
    }

    fn release(&self, k: usize) {
        if_current(&self.app, self.id, self.generation, |i, _| i.parts[k].busy = false);
    }

    fn direct(&self) -> MutexGuard<'_, Option<String>> {
        self.direct.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Asks the file server directly when we know it, falling back to the GitHub link
    /// when that temporary address has expired.
    async fn request(&self, p: Part) -> Result<Option<Response>, AppError> {
        let known = self.direct().clone();
        if let Some(url) = known {
            match request_part(&self.client, &url, p, self.size).await {
                Ok(Some(res)) => return Ok(Some(res)),
                Err(e) if e.kind == "busy" => return Err(e), // the address is fine
                _ => *self.direct() = None,
            }
        }
        let res = request_part(&self.client, &self.url, p, self.size).await?;
        if let Some(res) = res.as_ref().filter(|r| r.url().as_str() != self.url) {
            *self.direct() = Some(res.url().to_string());
        }
        Ok(res)
    }

    /// Writes one response into its slice. Returns early if paused or cancelled.
    async fn receive(&self, k: usize, mut res: Response) -> Result<(), AppError> {
        let Some(part) = self.part(k) else { return Ok(()) };
        let mut file = OpenOptions::new().write(true).open(&self.path).map_err(disk)?;
        file.seek(SeekFrom::Start(part.next)).map_err(disk)?;
        let (mut position, mut end) = (part.next, part.end);
        let mut block = Vec::with_capacity(BUFFER + (64 << 10));
        let mut flushed = Instant::now();
        loop {
            let (over, error) = match res.chunk().await {
                Ok(Some(chunk)) => {
                    block.extend_from_slice(&chunk);
                    (false, None)
                }
                Ok(None) => (true, None),
                Err(e) => (true, Some(offline(e))), // keep what did arrive
            };
            let due = over
                || block.len() >= BUFFER
                || flushed.elapsed() >= FLUSH_EVERY
                || position + block.len() as u64 >= end;
            if due {
                let written = if_current(&self.app, self.id, self.generation, |i, _| {
                    let p = &mut i.parts[k];
                    // `end` may have moved: another connection can take over the tail.
                    let take = block.len().min((p.end - p.next) as usize);
                    file.write_all(&block[..take])?;
                    p.next += take as u64;
                    i.received += take as u64;
                    Ok::<_, io::Error>((p.next, p.end))
                });
                match written {
                    Some(Ok(now)) => (position, end) = now,
                    Some(Err(e)) => return Err(disk(e)),
                    None => return Ok(()),
                }
                if position >= end {
                    return Ok(());
                }
                block.clear();
                flushed = Instant::now();
            }
            if over {
                return error.map_or(Ok(()), Err);
            }
        }
    }

    /// Finishes one part, reconnecting after drops.
    async fn fetch(&self, k: usize, mut first: Option<Response>) -> Result<(), AppError> {
        let mut tries = 0;
        loop {
            let Some(before) = self.part(k).filter(|p| p.next < p.end) else { return Ok(()) };
            let outcome = match first.take() {
                Some(res) => self.receive(k, res).await,
                None => match self.request(before).await {
                    Ok(Some(res)) => self.receive(k, res).await,
                    Ok(None) => Err(AppError::new("server", "The server stopped allowing partial downloads.")),
                    Err(e) => Err(e),
                },
            };
            let Some(after) = self.part(k).filter(|p| p.next < p.end) else { return Ok(()) };
            if let Err(e) = &outcome {
                // A full or missing disk won't fix itself. A host that refuses extra
                // connections is best answered by closing this one and leaving the rest.
                if e.kind == "io" || (e.kind == "busy" && self.connections.load(Ordering::SeqCst) > 1) {
                    return outcome;
                }
            }
            tries = if after.next > before.next { 0 } else { tries + 1 };
            if tries >= ATTEMPTS {
                return Err(outcome.err().unwrap_or_else(lost));
            }
            back_off(tries).await;
        }
    }

    /// One connection's life: take a piece, finish it, take the next.
    async fn work(&self, mut first: Option<(usize, Response)>) {
        loop {
            let (k, response) = match first.take() {
                Some((k, response)) => (k, Some(response)),
                None => match self.claim() {
                    Some(k) => (k, None),
                    None => return,
                },
            };
            if self.fetch(k, response).await.is_err() {
                self.release(k); // another connection picks it up
                return;
            }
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
                let now = (i.received.saturating_sub(last) as f64 / elapsed) as u64;
                i.speed = if i.speed == 0 { now } else { (i.speed + now) / 2 };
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

/// Downloads many pieces at once. `false` means the server can't do it, so use one stream.
async fn parallel(job: &Job) -> Result<bool, AppError> {
    let planned = if_current(&job.app, job.id, job.generation, |i, _| {
        if i.parts.is_empty() {
            i.parts = split(job.size);
            i.received = 0;
        }
        i.parts.iter_mut().for_each(|p| p.busy = false);
        claim(&mut i.parts).map(|k| (k, i.parts[k], job.size - i.received))
    });
    let Some(Some((lead, part, left))) = planned else { return Ok(true) }; // stopped, or nothing left
    {
        let items = lock(&job.app);
        save(&job.app, &items); // positions are on record before the file is sized
    }
    let file = OpenOptions::new().create(true).write(true).truncate(false).open(&job.path).map_err(disk)?;
    file.set_len(job.size).map_err(disk)?;
    drop(file);

    // The first answer tells us whether ranges work before opening more connections.
    let mut tries = 0;
    let first = loop {
        match job.request(part).await {
            Ok(answer) => break answer,
            Err(e) => {
                tries += 1;
                if tries >= 3 {
                    return Err(e);
                }
                back_off(tries).await;
                if !job.alive() {
                    return Ok(true);
                }
            }
        }
    };
    let Some(first) = first else { return Ok(false) };

    let connections = (left / MIN_STEAL).clamp(1, CONNECTIONS) as usize;
    job.connections.store(connections, Ordering::SeqCst);
    let mut first = Some((lead, first));
    let workers: Vec<_> = (0..connections)
        .map(|_| {
            let (job, start) = (job.clone(), first.take());
            tauri::async_runtime::spawn(async move {
                job.work(start).await;
                job.connections.fetch_sub(1, Ordering::SeqCst);
            })
        })
        .collect();
    report(job, || job.connections.load(Ordering::SeqCst) > 0).await;
    for worker in workers {
        let _ = worker.await;
    }
    // Whatever was given up on (say, a host that limits connections) is finished one at a time.
    if_current(&job.app, job.id, job.generation, |i, _| i.parts.iter_mut().for_each(|p| p.busy = false));
    while let Some(k) = job.claim() {
        job.fetch(k, None).await?;
    }
    Ok(true)
}

/// One connection, reconnecting after drops.
async fn single(job: &Job) -> Result<(), AppError> {
    let (mut tries, mut best) = (0, 0);
    loop {
        match stream(job).await {
            Err(e) if e.kind == "network" && job.alive() => {
                let have = fs::metadata(&job.path).map(|m| m.len()).unwrap_or(0);
                tries = if have > best { 0 } else { tries + 1 };
                best = best.max(have);
                if tries >= ATTEMPTS {
                    return Err(e);
                }
                back_off(tries.max(1)).await;
                if !job.alive() {
                    return Ok(());
                }
            }
            result => return result,
        }
    }
}

/// Streams the file, continuing from the partial file when the server allows it.
async fn stream(job: &Job) -> Result<(), AppError> {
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

    let mut block = Vec::with_capacity(BUFFER + (64 << 10));
    let (mut flushed, mut shown, mut bytes) = (Instant::now(), Instant::now(), 0u64);
    loop {
        let (over, error) = match res.chunk().await {
            Ok(Some(chunk)) => {
                block.extend_from_slice(&chunk);
                bytes += chunk.len() as u64;
                (false, None)
            }
            Ok(None) => (true, None),
            Err(e) => (true, Some(offline(e))),
        };
        if over || block.len() >= BUFFER || flushed.elapsed() >= FLUSH_EVERY {
            let elapsed = shown.elapsed().as_secs_f64();
            let due = elapsed >= 0.25;
            let written = if_current(&job.app, job.id, job.generation, |i, _| {
                file.write_all(&block)?;
                i.received += block.len() as u64;
                if due {
                    i.speed = (bytes as f64 / elapsed) as u64;
                }
                Ok::<_, io::Error>(i.received)
            });
            let Some(written) = written else { return Ok(()) };
            let received = written.map_err(disk)?;
            block.clear();
            flushed = Instant::now();
            if due {
                (shown, bytes) = (Instant::now(), 0);
                emit(&job.app, &lock(&job.app));
            }
            if over && error.is_none() && job.size > 0 && received < job.size {
                return Err(lost()); // the server hung up early
            }
        }
        if over {
            return error.map_or(Ok(()), Err);
        }
    }
}

async fn transfer(app: &AppHandle, id: u64, generation: u64) -> Result<(), AppError> {
    let Some((url, part, size, resumable)) = if_current(app, id, generation, |i, _| {
        i.on_disk(); // drops part positions that no longer match the file
        (i.url.clone(), i.part(), i.size, !i.parts.is_empty())
    }) else {
        return Ok(());
    };
    let client = github::download_client(&app.package_info().version.to_string())?;
    if let Some(dir) = part.parent() {
        let _ = fs::create_dir_all(dir); // the save folder may have been deleted while paused
    }
    let job = Job { app: app.clone(), id, generation, client, url, direct: Arc::default(), connections: Arc::default(), path: part.clone(), size };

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
    fn a_free_connection_takes_half_of_the_biggest_piece() {
        let size = 64 << 20;
        let mut parts = split(size);
        for _ in 0..CONNECTIONS {
            claim(&mut parts).unwrap(); // every piece gets its own connection first
        }
        assert_eq!(parts.len() as u64, CONNECTIONS);
        parts[3].next = parts[3].end; // one finishes early...
        parts[5].next += 1 << 20; // ...while another is a little ahead of the rest
        let k = claim(&mut parts).unwrap(); // ...so it takes over part of someone else's
        assert_eq!(k as u64, CONNECTIONS);
        let mut covered: Vec<Part> = parts.clone();
        covered.sort_by_key(|p| p.start);
        assert_eq!((covered[0].start, covered.last().unwrap().end), (0, size));
        assert!(covered.windows(2).all(|w| w[0].end == w[1].start));
        assert!(parts.iter().all(|p| p.next <= p.end));
    }

    #[test]
    fn tiny_leftovers_are_not_split_and_released_pieces_are_reused() {
        let mut parts = vec![Part { start: 0, next: 0, end: 2 * MIN_STEAL - 1, busy: true }];
        assert_eq!(claim(&mut parts), None);
        parts[0].busy = false;
        assert_eq!(claim(&mut parts), Some(0));
    }

    #[test]
    fn reads_the_resume_offset() {
        assert_eq!(range_start("bytes 100-199/200"), Some(100));
        assert_eq!(range_start("junk"), None);
    }
}
