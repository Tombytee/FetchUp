<div align="center">

<img src="src/assets/logo.svg" width="120" alt="FetchUp icon">

# FetchUp

**Paste a GitHub repo. Get the right Windows download.**

No more guessing which of 14 files is meant for your PC.

[![Latest release](https://img.shields.io/github/v/release/Tombytee/FetchUp?style=flat-square&color=6a59bd&label=version)](https://github.com/Tombytee/FetchUp/releases/latest)
[![Total downloads](https://img.shields.io/github/downloads/Tombytee/FetchUp/total?style=flat-square&color=6a59bd)](https://github.com/Tombytee/FetchUp/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/Tombytee/FetchUp/release.yml?style=flat-square&label=build)](https://github.com/Tombytee/FetchUp/actions)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-4b37a8?style=flat-square)

### [⬇️ Download the latest version](https://github.com/Tombytee/FetchUp/releases/latest)

[Why FetchUp](#-why-fetchup) •
[Install](#-install) •
[How to use](#-how-to-use) •
[Updates](#-updates) •
[Help](#-help) •
[Build it yourself](#%EF%B8%8F-build-it-yourself)

</div>

---

## 💜 Why FetchUp

| | Feature | What you get |
|:-:|---|---|
| 🎯 | **Smart matching** | Checks your Windows version and processor, then shows the best Installer first and Portable second |
| 📥 | **Download manager** | Live progress and speed, with pause, resume and retry |
| 🛡️ | **File checking** | Verifies the SHA-256 checksum when GitHub provides one |
| 🔄 | **Auto-updates** | New versions download in the background. You choose when to install |
| 🎨 | **Your look** | Light, Dark or System theme, plus snowfall and an icy Fetch button, toggled by the ❄️ button |
| 🔓 | **No account** | No sign-in and no token needed |

```mermaid
flowchart LR
    A[Paste a repo] --> B[Find latest release] --> C[Match your PC] --> D[Download]
```

## 📦 Install

Open the [latest release](https://github.com/Tombytee/FetchUp/releases/latest) and pick **one** file under **Assets**:

| File | Choose it if you want |
|---|---|
| **`FetchUp-…-Setup-x64.exe`** ⭐ Recommended | A normal install for your Windows account |
| **`FetchUp-…-Portable-x64.exe`** | No installation. Double-click and run |

> [!NOTE]
> FetchUp is not code-signed, so Windows may show **"Windows protected your PC"**.
> Click **More info**, then **Run anyway**.

## 🚀 How to use

### 1. Find a release

Paste either form and press **Enter**:

```text
Tombytee/FetchUp
https://github.com/Tombytee/FetchUp
```

Recent repositories stay in the sidebar. Turn on **Include pre-releases** to see early or test versions.

### 2. Download

Click **Download**. The file is saved to your Windows **Downloads** folder.

Prefer your browser? Use **Download in browser instead**, or **Copy link** to share the file.

### 3. Manage it in the Downloads tab

| Button | What it does |
|---|---|
| **Pause** / **Resume** | Stop now and continue later |
| **Retry** | Try a failed or cancelled download again |
| **Cancel** | Stop and delete the unfinished file |
| **Install** / **Run** / **Open** | Open the finished file (supported types only) |
| **Show in folder** | Find the file on your PC |
| **Remove** / **Clear completed** | Tidy the list. Finished files stay on your PC |

## 🔄 Updates

FetchUp checks for new versions by itself. When one is ready:

1. Click **Install Update**
2. FetchUp restarts
3. You see **You are updated** ✅

Change how often it checks in **Settings**.

## ❓ Help

<details>
<summary><b>The app doesn't open</b></summary>
<br>

FetchUp needs Microsoft WebView2. Windows 11 and up-to-date Windows 10 already have it. If yours doesn't, install it from [Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/).
</details>

<details>
<summary><b>"Repository not found"</b></summary>
<br>

Check the spelling. Only **public** repositories work.
</details>

<details>
<summary><b>"Rate limit" message</b></summary>
<br>

GitHub allows about 60 lookups per hour from one network. Wait until the time FetchUp shows, then try again.
</details>

<details>
<summary><b>A repository has no downloads</b></summary>
<br>

Some projects don't publish releases or Windows files. FetchUp can only show what the author uploaded.
</details>

<details>
<summary><b>The portable version can't update</b></summary>
<br>

Move it to a folder you can save files in, such as Desktop or Documents.
</details>

## 🛠️ Build it yourself

**Built with** Tauri 2 · Rust · React 19 · TypeScript · Vite

You need [Node.js 22](https://nodejs.org), [Rust](https://rustup.rs) and the [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/).

```bash
git clone https://github.com/Tombytee/FetchUp.git
cd FetchUp
npm ci
npm run tauri dev     # run while developing
npm run tauri build   # make a release build
```

Releases are built by [GitHub Actions](.github/workflows/release.yml) on every push. Version numbers are set automatically.

## ⚠️ Stay safe

FetchUp helps you download files, but it doesn't scan them or judge whether they're safe. A checksum only confirms the file arrived unchanged. Run software only from authors you trust.

---

<div align="center">

**Found a bug or have an idea?** [Open an issue](https://github.com/Tombytee/FetchUp/issues)

If FetchUp saved you some time, give it a ⭐

</div>
