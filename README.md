<div align="center">

<img src="src/assets/logo.svg" width="112" alt="FetchUp icon">

# FetchUp

**Paste a GitHub repo. Get the right Windows build.**

[![Latest release](https://img.shields.io/github/v/release/Tombytee/FetchUp?style=for-the-badge&color=6a59bd)](https://github.com/Tombytee/FetchUp/releases/latest)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-4b37a8?style=for-the-badge)
![Built with](https://img.shields.io/badge/Tauri%202-Rust%20%2B%20React-1d1650?style=for-the-badge)

[**Download the latest version**](https://github.com/Tombytee/FetchUp/releases/latest)

</div>

---

## Why FetchUp?

Release pages can list a dozen files with cryptic names. FetchUp reads the latest release, checks your
Windows version and CPU, and puts the build you most likely want right on top.

## Features

| | |
|---|---|
| **Smart picks** | Installer first, Portable second, every other asset still listed |
| **Knows your PC** | Detects Windows 10/11 and x64, x86 or ARM64 |
| **Quick input** | `owner/repo` or a full link, with Paste, Clear, Enter to fetch and recent repos |
| **Verify and share** | SHA-256 (when GitHub provides it), Copy hash, Copy link |
| **Download manager** | Pause, resume, retry and verify downloads inside the app |
| **Pre-releases** | One switch to include them |
| **Self-updating** | Downloads new versions in the background, you choose when to install |
| **Your look** | Light, System and Dark themes, clean slate UI, optional snowfall |

## Install

| File | Use it when |
|---|---|
| `FetchUp-x.y.z-Setup-x64.exe` | You want it installed for your user account |
| `FetchUp-x.y.z-Portable-x64.exe` | You want to run it from any folder you can write to |

> **SmartScreen:** the builds are not code-signed. If Windows warns you, choose **More info**, then **Run anyway**.
>
> **WebView2:** FetchUp needs Microsoft WebView2, already present on Windows 11 and up-to-date Windows 10.

## How to use

1. Paste a public repository, for example `Tombytee/FetchUp`.
2. Press **Enter**.
3. Hit **Download**. The file is saved to your Downloads folder; follow it in the **Downloads** tab.

Prefer your browser? Use **Download in browser instead**.

## Good to know

- Only **public** repositories are supported. No account or token needed.
- GitHub allows about 60 anonymous API requests per hour per network. FetchUp tells you when to retry.
- Files you download come from the repository's authors. Only run software you trust.

## Updates

FetchUp checks this repository for a newer version, downloads it, verifies its SHA-256 and offers
**Install Update**. You can turn off startup checks or change how often it checks in **Settings**.

## Build from source

Needs Node.js 22, Rust (stable) and the Microsoft C++ Build Tools.

```bash
npm ci
npm run tauri dev      # run locally
npm run tauri build    # build the installer and exe
cargo test --manifest-path src-tauri/Cargo.toml   # after one build
```

## Releasing

Every push to this repository builds both files and publishes the next `v0.7.x` release, starting at
`v0.7.0`. The patch number is picked from existing tags, so there is nothing to edit by hand.
Add `[skip ci]` to a commit message to push without releasing.

Keep `latest.json` attached to each release: the in-app updater reads it.
