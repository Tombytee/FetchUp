<div align="center">

<img src="src/assets/logo.svg" width="112" alt="FetchUp logo">

# FetchUp

### The right Windows build from any GitHub release

A fast desktop app built with **Rust** and **Tauri 2**. Paste a repository, get the file that fits your PC.

<br>

[![Latest release](https://img.shields.io/github/v/release/Tombytee/FetchUp?style=for-the-badge&label=release&color=6651c2)](https://github.com/Tombytee/FetchUp/releases/latest)
[![Total downloads](https://img.shields.io/github/downloads/Tombytee/FetchUp/total?style=for-the-badge&color=6651c2)](https://github.com/Tombytee/FetchUp/releases)
[![Build status](https://img.shields.io/github/actions/workflow/status/Tombytee/FetchUp/release.yml?style=for-the-badge&label=build)](https://github.com/Tombytee/FetchUp/actions)

![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)
![Tauri 2](https://img.shields.io/badge/Tauri_2-24C8DB?style=flat-square&logo=tauri&logoColor=white)
![React 19](https://img.shields.io/badge/React_19-20232A?style=flat-square&logo=react&logoColor=61DAFB)
![TypeScript](https://img.shields.io/badge/TypeScript-3178C6?style=flat-square&logo=typescript&logoColor=white)
![Windows 10 and 11](https://img.shields.io/badge/Windows_10_%7C_11-0078D4?style=flat-square)

<br>

**[Download for Windows](https://github.com/Tombytee/FetchUp/releases/latest)** &nbsp;·&nbsp; [Feedback](#bug-reports-and-feedback) &nbsp;·&nbsp; [Developer](#about-the-developer)

<br>

<img src="docs/screenshot.png" width="860" alt="FetchUp showing the Installer and Portable builds of a release">

</div>

<br>

## Why FetchUp

Release pages often list many files with similar names, built for different systems and processors. FetchUp reads the latest release of any public GitHub repository, checks your Windows version and CPU, and puts the matching **Installer** and **Portable** builds first. Every other file stays one click away.

## Highlights

<table>
<tr>
<td width="50%" valign="top">

**Smart matching**<br>
Detects x64, x86 and ARM64, then ranks the files that suit your PC.

</td>
<td width="50%" valign="top">

**Built-in download manager**<br>
Up to 16 parallel connections, where a free one takes over work from a slower one. Pause, resume, retry and cancel.

</td>
</tr>
<tr>
<td width="50%" valign="top">

**Checksum verification**<br>
Checks SHA-256 whenever GitHub publishes it for a file.

</td>
<td width="50%" valign="top">

**Automatic updates**<br>
New versions download in the background. You decide when to install.

</td>
</tr>
<tr>
<td width="50%" valign="top">

**Polished interface**<br>
Light, Dark and System themes, with optional snowfall and a frosted Fetch button.

</td>
<td width="50%" valign="top">

**No sign-in**<br>
Works with public repositories without an account or access token.

</td>
</tr>
<tr>
<td width="50%" valign="top">

**Built-in feedback**<br>
Write a bug report or idea in the app and finish it on GitHub.

</td>
<td width="50%" valign="top">

**Quick reuse**<br>
A copied GitHub link is filled in at launch, plus recent repositories, download links and SHA-256 hashes.

</td>
</tr>
</table>

## Get started

### 1. Install

Download one file from the [latest release](https://github.com/Tombytee/FetchUp/releases/latest).

| Edition | File | Best for |
|---|---|---|
| **Installer** (recommended) | `FetchUp-x.y.z-Setup-x64.exe` | Everyday use |
| **Portable** | `FetchUp-x.y.z-Portable-x64.exe` | Running without installation |

> [!NOTE]
> FetchUp is not code-signed, so Windows may show "Windows protected your PC". Select **More info**, then **Run anyway**.

#### Or install from the terminal

Open **PowerShell** and run:

```powershell
irm https://raw.githubusercontent.com/Tombytee/FetchUp/main/install.ps1 | iex
```

The [script](install.ps1) downloads the latest installer, checks its SHA-256 and installs FetchUp for the current user, without administrator rights. This route usually skips the SmartScreen prompt, so read the script first if you want to know what it runs.

### 2. Fetch

Enter a repository in either form and press **Enter**:

```text
Tombytee/FetchUp
https://github.com/Tombytee/FetchUp
```

### 3. Download

Select **Download** and follow the progress in the **Downloads** tab. Files are saved to `Downloads\FetchUp`, or to any folder you choose in **Settings**.

## Bug reports and feedback

Open the **About** tab and select **Report a bug**.

1. Choose **Bug report**, **Feature request** or **Feedback**.
2. Add a title and a description. Bug reports can include steps to reproduce.
3. Select **Open on GitHub**, review the pre-filled issue and submit it.

The app version, Windows version and CPU type can be added to the report, or left out with one switch. Long reports are copied to the clipboard so you can paste them into the issue.

> [!IMPORTANT]
> Issues are public and need a GitHub account. Do not include passwords or personal details.

## Built with Rust

The interface is React. The heavy lifting happens in a native Rust core.

| Layer | Technology | Responsibility |
|---|---|---|
| **Core** | Rust | GitHub API, asset ranking, downloads, SHA-256 checks, updates and system detection |
| **Shell** | Tauri 2 | Native window using the system WebView2, with no bundled browser |
| **Interface** | React 19, TypeScript, Vite | Views, themes and animations |
| **Delivery** | GitHub Actions, NSIS | Installer and Portable builds, published on every push |

Release builds use link-time optimisation and stripped symbols to keep the executable lean.

## Security

- The download manager accepts only files hosted on GitHub.
- A file that fails its SHA-256 check is deleted.
- Downloads are marked as coming from the internet, so Windows security checks still apply.
- Scripts are never launched from the app.
- The clipboard is read once at launch to find a GitHub link. Turn this off in **Settings**.

FetchUp does not scan files or judge whether they are safe. Run software only from authors you trust.

## Troubleshooting

<details>
<summary><b>The app does not open</b></summary>
<br>

Install [Microsoft WebView2](https://developer.microsoft.com/microsoft-edge/webview2/). Windows 11 and up-to-date Windows 10 already include it.
</details>

<details>
<summary><b>Repository not found</b></summary>
<br>

Check the spelling. Only public repositories are supported.
</details>

<details>
<summary><b>Rate limit reached</b></summary>
<br>

GitHub allows about 60 requests per hour from one network. Try again later.
</details>

<details>
<summary><b>The portable version cannot update</b></summary>
<br>

Move it to a folder you can write to, such as Desktop or Documents.
</details>

## Build from source

Install [Node.js 22](https://nodejs.org), [Rust](https://rustup.rs) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/), then run:

```bash
git clone https://github.com/Tombytee/FetchUp.git
cd FetchUp
npm ci
npm run tauri dev      # development
npm run tauri build    # release build
```

## About the developer

<div align="center">

<img src="https://i.ibb.co/yFD8pngv/file-00000000391c9211bd74f3bd3926f144.png" width="120" alt="Subham Kumar Prusty">

### Subham Kumar Prusty (Tombytee) 🇮🇳

Independent AI-Assisted Developer

[![GitHub](https://img.shields.io/badge/GitHub-181717?style=flat-square&logo=github&logoColor=white)](https://github.com/Tombytee)
[![Instagram](https://img.shields.io/badge/Instagram-E4405F?style=flat-square&logo=instagram&logoColor=white)](https://www.instagram.com/im.xubhh/)
[![Threads](https://img.shields.io/badge/Threads-000000?style=flat-square&logo=threads&logoColor=white)](https://www.threads.com/@tombytee)
[![X](https://img.shields.io/badge/X-000000?style=flat-square&logo=x&logoColor=white)](https://x.com/Tombytee)
[![YouTube](https://img.shields.io/badge/YouTube-FF0000?style=flat-square&logo=youtube&logoColor=white)](https://youtube.com/@tom-bytee?si=EruP5ilb7CCxVFnC)

</div>

---

<div align="center">

[Releases](https://github.com/Tombytee/FetchUp/releases) &nbsp;·&nbsp; [Issues](https://github.com/Tombytee/FetchUp/issues) &nbsp;·&nbsp; [New issue](https://github.com/Tombytee/FetchUp/issues/new)

<sub>Made with Rust for Windows</sub>

</div>
