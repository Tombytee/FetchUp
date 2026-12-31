//! GitHub access: URL parsing, release fetching and friendly, typed errors.
use reqwest::{header, Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use std::{
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Serialize)]
pub struct AppError {
    pub kind: &'static str,
    pub message: String,
}

impl AppError {
    pub fn new(kind: &'static str, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub download_count: u64,
    pub browser_download_url: String,
    /// `sha256:<hex>`; GitHub omits it for older uploads.
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub name: Option<String>,
    pub draft: bool,
    pub prerelease: bool,
    pub published_at: Option<String>,
    pub html_url: String,
    pub assets: Vec<Asset>,
}

/// One shared client per purpose, so connections (and their TLS handshakes) are reused.
pub fn client(version: &str) -> Result<Client, AppError> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    shared(&CLIENT, || builder(version))
}

/// For file downloads: HTTP/1.1, so every parallel part really gets its own connection.
pub fn download_client(version: &str) -> Result<Client, AppError> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    shared(&CLIENT, || builder(version).http1_only())
}

fn shared(cell: &OnceLock<Client>, make: impl FnOnce() -> reqwest::ClientBuilder) -> Result<Client, AppError> {
    match cell.get() {
        Some(client) => Ok(client.clone()),
        None => {
            let client = finish(make())?;
            Ok(cell.get_or_init(|| client).clone())
        }
    }
}

fn builder(version: &str) -> reqwest::ClientBuilder {
    Client::builder()
        .user_agent(format!("FetchUp/{version}"))
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
}

fn finish(builder: reqwest::ClientBuilder) -> Result<Client, AppError> {
    builder
        .build()
        .map_err(|e| AppError::new("network", format!("Could not start networking: {e}")))
}

/// Accepts `owner/repo`, full URLs, `.git` suffixes and SSH remotes.
pub fn parse_repo(input: &str) -> Result<(String, String), AppError> {
    let bad = || AppError::new("invalid", "Enter a GitHub repository as owner/repo or a github.com link.");
    let mut s = input.trim();
    if let Some(rest) = s.strip_prefix("git@github.com:") {
        s = rest;
    } else {
        for scheme in ["https://", "http://"] {
            s = s.strip_prefix(scheme).unwrap_or(s);
        }
        s = s.strip_prefix("www.").unwrap_or(s);
        if let Some(rest) = s.strip_prefix("github.com/") {
            s = rest;
        } else if s.split('/').next().is_some_and(|first| first.contains('.')) {
            // Owners cannot contain dots, so this is some other website.
            return Err(bad());
        }
    }
    let s = s.split(['?', '#']).next().unwrap_or("");
    let mut parts = s.split('/').filter(|p| !p.is_empty());
    let owner = parts.next().ok_or_else(bad)?;
    let repo = parts.next().ok_or_else(bad)?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    let valid = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.len() <= 100
            && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    if valid(owner) && valid(repo) {
        Ok((owner.to_string(), repo.to_string()))
    } else {
        Err(bad())
    }
}

fn header_num(res: &Response, name: &str) -> Option<u64> {
    res.headers().get(name)?.to_str().ok()?.parse().ok()
}

fn network(e: reqwest::Error) -> AppError {
    if e.is_timeout() {
        AppError::new("network", "GitHub took too long to respond. Try again.")
    } else {
        AppError::new("network", "Can't reach GitHub. Check your internet connection.")
    }
}

async fn get(client: &Client, url: &str) -> Result<Response, AppError> {
    let send = || {
        client
            .get(url)
            .header(header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
    };
    // A reused connection can have gone stale, or the network blinked: try once more.
    let res = match send().await {
        Ok(res) => res,
        Err(e) if !e.is_timeout() => send().await.map_err(network)?,
        Err(e) => return Err(network(e)),
    };
    let status = res.status();
    if status.is_success() {
        return Ok(res);
    }
    let retry_after = header_num(&res, "retry-after");
    let exhausted = header_num(&res, "x-ratelimit-remaining") == Some(0);
    if status == StatusCode::TOO_MANY_REQUESTS
        || (status == StatusCode::FORBIDDEN && (exhausted || retry_after.is_some()))
    {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let wait = retry_after
            .or_else(|| header_num(&res, "x-ratelimit-reset").map(|r| r.saturating_sub(now)))
            .unwrap_or(60);
        return Err(AppError::new(
            "rate_limit",
            format!("GitHub rate limit reached. Try again in about {} min.", wait.div_ceil(60).max(1)),
        ));
    }
    Err(match status {
        StatusCode::NOT_FOUND => AppError::new(
            "not_found",
            "Repository not found. It may be private, renamed or misspelled.",
        ),
        StatusCode::UNAVAILABLE_FOR_LEGAL_REASONS | StatusCode::FORBIDDEN => {
            AppError::new("blocked", "GitHub is refusing access to this repository.")
        }
        s => AppError::new("server", format!("GitHub returned an error ({}).", s.as_u16())),
    })
}

/// Published releases, newest first (drafts removed).
pub async fn releases(client: &Client, owner: &str, repo: &str) -> Result<Vec<Release>, AppError> {
    let url = format!("https://api.github.com/repos/{owner}/{repo}/releases?per_page=30");
    let mut list: Vec<Release> = get(client, &url)
        .await?
        .json()
        .await
        .map_err(|_| AppError::new("server", "GitHub sent an unreadable response."))?;
    list.retain(|r| !r.draft);
    list.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    Ok(list)
}

/// The release GitHub flags as "latest". It can be older than the 30 listed.
pub async fn latest(client: &Client, owner: &str, repo: &str) -> Option<Release> {
    let url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    get(client, &url).await.ok()?.json().await.ok()
}

#[cfg(test)]
mod tests {
    use super::parse_repo;

    #[test]
    fn parses_common_forms() {
        for input in [
            "Tombytee/FetchUp",
            "https://github.com/Tombytee/FetchUp",
            "github.com/Tombytee/FetchUp/releases/tag/v1?x=1",
            "git@github.com:Tombytee/FetchUp.git",
            "  https://www.github.com/Tombytee/FetchUp.git/ ",
        ] {
            assert_eq!(parse_repo(input).unwrap(), ("Tombytee".into(), "FetchUp".into()), "{input}");
        }
    }

    #[test]
    fn rejects_junk() {
        for input in ["", "justone", "https://gitlab.com/a/b", "a/..", "a b/c"] {
            assert!(parse_repo(input).is_err(), "{input}");
        }
    }
}
