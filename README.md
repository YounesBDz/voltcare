<div align="center">

<a href="https://github.com/YounesBDz/voltcare/releases/latest">
  <img src="assets/hero-banner.svg" width="100%" alt="VoltCare — Offline Windows PC Manager Desktop App" />
</a>

<br /><br />

<a href="https://github.com/YounesBDz/voltcare/releases/latest">
  <img src="assets/get-it-on-github.svg" height="54" alt="Get it on GitHub Releases" />
</a>
&nbsp;&nbsp;
<a href="https://github.com/YounesBDz/voltcare/releases/download/v3.1.0/VoltCare-v3.1.0-Windows-x64.zip">
  <img src="assets/download-zip.svg" height="54" alt="Download Portable VoltCare ZIP" />
</a>

<br /><br />

![Engine: Rust](https://img.shields.io/badge/engine-Rust-dea584?style=flat&logo=rust&logoColor=white&labelColor=1E293B)
![UI: Tauri v2](https://img.shields.io/badge/UI-Tauri%20v2%20%C2%B7%20WebView2-24C8DB?style=flat&logo=tauri&logoColor=white&labelColor=1E293B)
![OS: Windows 10 / 11](https://img.shields.io/badge/OS-Windows%2010%20%2F%2011-0078D6?style=flat&logo=windows11&logoColor=white&labelColor=1E293B)
![Mode: 100% Offline](https://img.shields.io/badge/mode-100%25%20Offline-10B981?style=flat&labelColor=1E293B)
[![License: MIT](https://img.shields.io/badge/license-MIT-3B82F6?style=flat&logo=opensourceinitiative&logoColor=white&labelColor=1E293B)](LICENSE)

[![Release: v3.1.0](https://img.shields.io/badge/release-v3.1.0-F59E0B?style=flat&logo=github&logoColor=white&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/releases/tag/v3.1.0)
[![Build: GitHub Attested](https://img.shields.io/badge/build-Verified%20Provenance-10B981?style=flat&logo=githubactions&logoColor=white&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/actions)
[![Stars](https://img.shields.io/github/stars/YounesBDz/voltcare?style=flat&color=10B981&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/stargazers)
[![Downloads](https://img.shields.io/github/downloads/YounesBDz/voltcare/total?style=flat&color=38BDF8&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/releases)

<br />

[Why VoltCare](#why-voltcare) · [Core Features](#core-features) · [Safety Guarantees](#safety-guarantees) · [Verified Builds](#verified-builds--checksums-v300) · [Build](#build-from-source) · [Wiki](docs/Home.md)

</div>

---

> [!TIP]
> **Double-click `voltcare.exe` and go — zero installation, zero background daemon, zero internet required.**  
> Companion desktop app to **[VoltOpt](https://github.com/YounesBDz/voltopt)** — built with **Rust + Tauri v2** as a clean, open-source alternative to Microsoft PC Manager.

---

## Why VoltCare?

| Capability | **VoltCare** | Microsoft PC Manager | Commercial "PC Cleaners" |
|---|:---:|:---:|:---:|
| **100% Offline & Zero Telemetry** | Yes | No | No |
| **Native Desktop GUI (Double-Click `.exe`)** | Rust + Tauri v2 | Heavy WebView/Edge | Bloated + Ads |
| **Zero Background Service / Tray Bloat** | Runs only when open | Always-running service | Always-running + popups |
| **Dry-Run Preview Before Cleaning Junk** | Always | Partial | Upsell paywall |
| **Reversible Startup ON/OFF Switches** | Yes | Partial | Partial |
| **Native Win32 RAM Working-Set Trim** | Yes (`EmptyWorkingSet`) | Yes | Fake / placebo |
| **Open-Source + Verified GitHub Actions Build** | MIT + Provenance | Closed Source | Closed Source |

---

## Core Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Windows 11 Fluent Dashboard &amp; Mini Bar</h3>
      <p><strong>Dark &amp; Light Fluent themes</strong>, real-time CPU, RAM, Disk, Network RX/TX &amp; Temperature telemetry, live 60-second Canvas charts, intelligent recommendations, 1-click <strong>PC Boost</strong>, and an always-on-top <strong>Floating Mini Bar</strong>.</p>
    </td>
    <td width="50%" valign="top">
      <h3>PC Optimization, Health Check &amp; Scheduler</h3>
      <p>Safe dry-run junk &amp; browser cache cleaner (Chrome, Edge, Brave, Temp, Recycle Bin, Crash Dumps), <strong>Custom Cleanup Rules</strong>, <strong>Windows Task Scheduler</strong> automatic maintenance, and exportable <strong>System Health Check</strong> reports.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Storage &amp; Application Management</h3>
      <p>Interactive <strong>Disk Analyzer</strong>, <strong>Large File Finder</strong>, exact <strong>SHA-256 Duplicate File Finder</strong>, <strong>Downloads Analyzer</strong>, <strong>Storage Sense</strong> toggle, plus <strong>Installed Apps Uninstaller</strong> with <strong>Deep Leftover Scanner</strong>, reversible Startup switches &amp; Process Manager.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Security, Windows Repair &amp; Toolbox</h3>
      <p><strong>Microsoft Defender</strong> status/scans/signature updates, Firewall &amp; Network Diagnostics, <strong>Taskbar Repair</strong>, <strong>DISM / SFC</strong>, <strong>System Restore Points</strong>, plus <strong>Screenshot / Screen &amp; Audio Recorder</strong>, <strong>Offline WinRT OCR</strong>, Scratchpad, Currency Converter &amp; Windows Utilities.</p>
    </td>
  </tr>
</table>

---

## All 9 Workspace Modules

<details open>
<summary><strong>Click to inspect every built-in module in VoltCare v3.0.0</strong></summary>

| Module | What It Does |
|---|---|
| **1. Dashboard** | Windows 11 Fluent overview (Dark & Light themes), live CPU, RAM, Disk, Network RX/TX & Temperature telemetry, 60-second Canvas chart, intelligent recommendations, 1-click **PC Boost**, and always-on-top **Mini Floating Bar**. |
| **2. PC Optimization** | Dry-run junk & browser cache cleaner (Temp, Windows Temp, Recycle Bin, Crash Dumps, Chrome/Edge/Brave), native Win32 `EmptyWorkingSet` RAM boost, and offline **Custom Cleanup Rules**. |
| **3. Health Check** | Audits junk files, startup load, pending Windows Update reboot, Windows Update service status, and system drive health — exports a full `.txt` health report. |
| **4. Storage Management** | Interactive **Disk Space Analyzer** (click-to-drill-down), **Large File Finder**, exact **SHA-256 Duplicate File Finder**, **Downloads Folder Analyzer**, and **Windows Storage Sense** integration. |
| **5. Application Management** | Installed Apps list + Uninstaller + **Deep Uninstall Leftover Scanner** (restricted to AppData/ProgramData with confirmation), reversible Startup Apps ON/OFF switches, and Process Manager with High-Resource highlights. |
| **6. Security & Protection** | Real **Microsoft Defender** status (`Get-MpComputerStatus`), Quick/Full Scan, Signature Updates, Windows Firewall (Domain/Private/Public) status, Windows Update & Pop-up settings, and **Network Latency/Jitter Diagnostics**. |
| **7. Windows Repair** | Safe **Taskbar Repair** (`explorer.exe` refresh), Restore Default Apps, **DISM `/CheckHealth`**, **SFC `/scannow`**, Flush DNS, Reset Winsock, and **System Restore Point** viewer & creator. |
| **8. Toolbox** | Screenshot Tool, Screen & Audio Recorder, **Offline WinRT Clipboard OCR**, Scratchpad/Notepad, Offline Currency Converter, Calculator, Weather, Floating Mini Bar, and Windows Admin Utilities (`taskmgr`, `resmon`, `cleanmgr`, `services`, `devmgmt`). |
| **9. Logs & Schedule** | **Windows Task Scheduler** automatic maintenance (`Daily` / `Weekly` / `Monthly`) and timestamped Operation Logs with `.txt` export. |

</details>

---

## Safety Guarantees

> [!IMPORTANT]
> - **100% Offline:** Zero network calls, zero telemetry, zero ads.
> - **Symlink & Reparse Point Protection:** Junk scanning and disk sizing never follow symlinks or Windows reparse points.
> - **Protected OS Processes:** Critical Windows processes (`System`, `Registry`, `Memory Compression`, `smss.exe`, `csrss.exe`, `wininit.exe`, `services.exe`, `lsass.exe`, `winlogon.exe`, and `voltcare.exe` itself) are always protected from RAM trimming and termination.

---

## Verified Builds & Checksums (`v3.0.0`)

Every official release is compiled directly on GitHub Actions (`windows-latest`), passes `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, and `cargo test --workspace`, and is cryptographically attested via **`actions/attest-build-provenance`**.

| Asset | SHA-256 (`v3.0.0`) |
|---|---|
| [`VoltCare-v3.0.0-Windows-x64.zip`](https://github.com/YounesBDz/voltcare/releases/download/v3.0.0/VoltCare-v3.0.0-Windows-x64.zip) | `f7825d5757cfc24b74458d815bca2a57fb6de328ae2da8aba32c952a54a32718` |
| [`voltcare.exe`](https://github.com/YounesBDz/voltcare/releases/download/v3.0.0/voltcare.exe) | `0cbcb7ee554b0e722bd0e40aae677ec7332f3fa5b2851391e3cb0cdf302c76fe` |

Verify provenance & hash locally with GitHub CLI:

```powershell
gh attestation verify .\voltcare.exe --repo YounesBDz/voltcare
Get-FileHash .\voltcare.exe -Algorithm SHA256
```

---

## Build from Source

**Prerequisites:** Windows 10/11 (`x86_64`), [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`), Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/YounesBDz/voltcare.git
cd voltcare
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo build --release -p voltcare
```

The standalone portable desktop app is built at **`target/release/voltcare.exe`**.

---

## Documentation & Ecosystem

- **Companion App:** **[VoltOpt](https://github.com/YounesBDz/voltopt)** — Universal Offline Laptop Gaming Optimizer & Hardware Auditor (Rust + Tauri v2)
- **Project Info:** [CHANGELOG.md](CHANGELOG.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md) · [MIT License](LICENSE) · [Wiki](docs/Home.md)

---

<div align="center">

**Built with Rust & Tauri v2 by [YounesBDz](https://github.com/YounesBDz) · Licensed under [MIT](LICENSE)**  
If **VoltCare** helps keep your Windows PC clean and responsive, consider giving the repo a **Star**!

</div>
