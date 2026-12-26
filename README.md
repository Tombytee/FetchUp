<div align="center">

<img src="src/assets/logo.svg" width="96" alt="FetchUp icon">

# FetchUp

Paste a GitHub repository. Get the right Windows download.

[![Latest release](https://img.shields.io/github/v/release/Tombytee/FetchUp?style=flat-square&color=6651c2&label=release)](https://github.com/Tombytee/FetchUp/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-6651c2?style=flat-square)

**[Download the latest version](https://github.com/Tombytee/FetchUp/releases/latest)**

<br>

<img src="docs/screenshot.png" width="820" alt="FetchUp showing the Installer and Portable builds of a release">

</div>

## Overview

Release pages often list many files with similar names. FetchUp reads the latest release of any public GitHub repository, checks your Windows version and processor, and puts the matching Installer and Portable builds first. All other files stay available below them.

## Features

- **Matched to your PC.** Detects x64, x86 and ARM64.
- **Built-in downloads.** Live speed and progress, with pause, resume and retry.
- **Checksum verification.** Checks SHA-256 when GitHub publishes it.
- **Automatic updates.** New versions download in the background and install when you choose.
- **Light, Dark and System themes**, with an optional winter effect.
- **No account or token required.**

## Installation

Download one of these from the [latest release](https://github.com/Tombytee/FetchUp/releases/latest):

| File | Use it when |
|---|---|
| `FetchUp-x.y.z-Setup-x64.exe` | You want a normal installation (recommended) |
| `FetchUp-x.y.z-Portable-x64.exe` | You want to run it without installing |

> [!NOTE]
> FetchUp is not code-signed, so Windows may show "Windows protected your PC". Select **More info**, then **Run anyway**.

## Usage

1. Paste `owner/repo` or a GitHub link and press **Enter**.
2. Select **Download**. Files are saved to your Downloads folder.
3. Open the **Downloads** tab to pause, resume, retry, install or locate a file.

Turn on **Include pre-releases** to see test versions. The snowflake button in the top-right corner switches the winter effect on or off.

## Troubleshooting

| Problem | What to do |
|---|---|
| The app does not open | Install [Microsoft WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) |
| Repository not found | Check the spelling. Only public repositories work |
| Rate limit reached | GitHub allows about 60 requests per hour per network. Try again later |
| No files listed | The project has not published any release files |
| Portable version cannot update | Move it to a folder you can write to, such as Desktop |

## Building from source

Requires [Node.js 22](https://nodejs.org), [Rust](https://rustup.rs) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/). Built with Tauri 2, Rust, React 19 and TypeScript.

```bash
git clone https://github.com/Tombytee/FetchUp.git
cd FetchUp
npm ci
npm run tauri dev      # development
npm run tauri build    # release build
```

GitHub Actions builds and publishes a release on every push. Version numbers are assigned automatically.

## Safety

FetchUp does not scan files or judge whether they are safe. A matching checksum only confirms that a file arrived unchanged. Run software only from authors you trust.

---

<div align="center">

[Report a bug or suggest a feature](https://github.com/Tombytee/FetchUp/issues)

</div>
