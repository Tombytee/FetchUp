//! Sorts release assets into Installer, Portable and Other for this PC.
use crate::github::Asset;
use crate::system::{Arch, SystemInfo};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Installer,
    Portable,
    Other,
}

#[derive(Debug, Serialize)]
pub struct RankedAsset {
    pub name: String,
    pub size: u64,
    pub downloads: u64,
    pub url: String,
    pub sha256: Option<String>,
    pub kind: Kind,
    pub arch: Option<Arch>,
    pub recommended: bool,
}

/// Lowercase words of a file name; `x86_64` is folded into `x64` first.
fn tokens(name: &str) -> Vec<String> {
    name.to_ascii_lowercase()
        .replace("x86_64", "x64")
        .replace("x86-64", "x64")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

fn has(t: &[String], words: &[&str]) -> bool {
    t.iter().any(|x| words.contains(&x.as_str()))
}

fn arch_of(t: &[String]) -> Option<Arch> {
    if has(t, &["arm64", "aarch64", "winarm64"]) {
        Some(Arch::Arm64)
    } else if has(t, &["x64", "amd64", "win64", "64bit"]) {
        Some(Arch::X64)
    } else if has(t, &["x86", "ia32", "i386", "i686", "win32", "32bit"]) {
        Some(Arch::X86)
    } else {
        None
    }
}

fn kind_of(name: &str, t: &[String]) -> Kind {
    let lower = name.to_ascii_lowercase();
    let foreign = has(t, &["linux", "darwin", "mac", "macos", "osx", "apple", "android", "ios", "freebsd"]);
    let source = has(t, &["source", "src", "symbols", "pdb", "debug"]);
    if foreign || source {
        return Kind::Other;
    }
    let ext = lower.rsplit('.').next().unwrap_or("");
    let says_portable = lower.contains("portable");
    let says_setup = lower.contains("setup") || lower.contains("install");
    let windows_hint = has(t, &["win", "windows", "win32", "win64", "winarm64"]);
    match ext {
        "msi" | "msix" | "msixbundle" | "appx" | "appxbundle" => Kind::Installer,
        "exe" if says_portable => Kind::Portable,
        "exe" if says_setup => Kind::Installer,
        // A bare .exe with no setup wording is normally a standalone program.
        "exe" => Kind::Portable,
        "zip" | "7z" if says_portable || windows_hint => Kind::Portable,
        _ => Kind::Other,
    }
}

/// Higher is better; `None` means the file cannot run on this PC.
fn fit(asset: Option<Arch>, sys: &SystemInfo) -> Option<u8> {
    match (sys.arch, asset) {
        (s, Some(a)) if s == a => Some(4),
        (_, None) => Some(3),
        (Arch::X64, Some(Arch::X86)) => Some(2),
        // x64 emulation on ARM needs Windows 11.
        (Arch::Arm64, Some(Arch::X64)) if sys.build >= 22000 => Some(2),
        (Arch::Arm64, Some(Arch::X86)) => Some(1),
        _ => None,
    }
}

fn ext_score(name: &str) -> u8 {
    match name.to_ascii_lowercase().rsplit('.').next() {
        Some("exe") => 3,
        Some("msi") | Some("msixbundle") => 2,
        Some("zip") => 1,
        _ => 0,
    }
}

fn sha256_of(digest: &str) -> Option<String> {
    let hex = digest.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
}

/// Order: best installer, best portable, other compatible builds, everything else.
pub fn rank(assets: &[Asset], sys: &SystemInfo) -> Vec<RankedAsset> {
    let mut scored: Vec<(u8, u8, RankedAsset)> = assets
        .iter()
        .map(|a| {
            let t = tokens(&a.name);
            let arch = arch_of(&t);
            let score = fit(arch, sys);
            let kind = if score.is_some() { kind_of(&a.name, &t) } else { Kind::Other };
            let item = RankedAsset {
                name: a.name.clone(),
                size: a.size,
                downloads: a.download_count,
                url: a.browser_download_url.clone(),
                sha256: a.digest.as_deref().and_then(sha256_of),
                kind,
                arch,
                recommended: false,
            };
            (score.unwrap_or(0), ext_score(&a.name), item)
        })
        .collect();

    scored.sort_by(|a, b| (b.0, b.1, b.2.downloads).cmp(&(a.0, a.1, a.2.downloads)));

    let mut out: Vec<RankedAsset> = Vec::with_capacity(scored.len());
    for wanted in [Kind::Installer, Kind::Portable] {
        if let Some(i) = scored.iter().position(|s| s.2.kind == wanted) {
            let mut item = scored.remove(i).2;
            item.recommended = true;
            out.push(item);
        }
    }
    out.extend(scored.into_iter().map(|s| s.2));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset { name: name.into(), size: 1, download_count: 0, browser_download_url: String::new(), digest: None }
    }

    fn sys(arch: Arch, build: u32) -> SystemInfo {
        SystemInfo { os: String::new(), arch, build }
    }

    #[test]
    fn only_valid_sha256_digests_are_shown() {
        let hex = "a".repeat(64);
        assert_eq!(sha256_of(&format!("sha256:{hex}")), Some(hex));
        assert_eq!(sha256_of("sha256:nope"), None);
        assert_eq!(sha256_of("md5:abc"), None);
    }

    #[test]
    fn installer_first_portable_second() {
        let list = ["app-linux-x64.tar.gz", "App-Portable-x64.exe", "App-Setup-x86.exe", "App-Setup-x64.exe", "App-Setup-arm64.exe"];
        let ranked = rank(&list.map(asset), &sys(Arch::X64, 19045));
        assert_eq!(ranked[0].name, "App-Setup-x64.exe");
        assert_eq!(ranked[1].name, "App-Portable-x64.exe");
        assert!(ranked[0].recommended && ranked[1].recommended);
        assert_eq!(ranked.len(), 5);
        assert!(ranked[2..].iter().all(|a| !a.recommended));
    }

    #[test]
    fn mac_and_arm_files_are_never_recommended_on_x64() {
        let ranked = rank(&["tool-darwin-x64.zip", "tool-win-arm64.zip"].map(asset), &sys(Arch::X64, 22631));
        assert!(ranked.iter().all(|a| a.kind == Kind::Other && !a.recommended));
    }

    #[test]
    fn arm_prefers_native_and_respects_windows_10() {
        let files = ["a-x64.msi", "a-arm64.msi"].map(asset);
        assert_eq!(rank(&files, &sys(Arch::Arm64, 22631))[0].name, "a-arm64.msi");
        let only_x64 = ["a-x64.msi"].map(asset);
        assert!(!rank(&only_x64, &sys(Arch::Arm64, 19045))[0].recommended);
    }

    #[test]
    fn x86_64_is_not_mistaken_for_x86() {
        assert_eq!(arch_of(&tokens("app-x86_64-pc-windows-msvc.zip")), Some(Arch::X64));
    }
}
