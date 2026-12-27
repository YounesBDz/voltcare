<div align="center">

<a href="https://github.com/YounesBDz/voltcare/releases/latest">
  <img src="assets/hero-banner.svg" width="100%" alt="VoltCare" />
</a>

<br /><br />

<a href="https://github.com/YounesBDz/voltcare/releases/latest"><img src="assets/get-it-on-github.svg" height="54" alt="Get it on GitHub Releases" /></a>
&nbsp;&nbsp;
<a href="https://github.com/YounesBDz/voltcare/releases/download/v3.1.0/VoltCare-v3.1.0-Windows-x64.zip"><img src="assets/download-zip.svg" height="54" alt="Download Portable VoltCare ZIP" /></a>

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

[How it compares](#how-it-compares) · [Features](#features) · [Safety guarantees](#safety-guarantees) · [Verified builds](#verified-builds-and-checksums-v300) · [Build](#build-from-source) · [Wiki](docs/Home.md)

</div>

---

> [!TIP]
> Portable single `.exe` with no installer, no background service, and no internet connection required.  
> Companion app to [VoltOpt](https://github.com/YounesBDz/voltopt), built with Rust and Tauri v2 as an open-source alternative to Microsoft PC Manager.

---

## How it compares

| Capability | VoltCare | Microsoft PC Manager | Commercial PC cleaners |
|---|:---:|:---:|:---:|
| Offline with zero telemetry | Yes | No | No |
| Desktop runtime | Rust + Tauri v2 | WebView / Edge | Bloated + ads |
| Background service | Runs only when open | Always-running service | Always-running + popups |
| Dry-run preview before deleting junk | Always | Partial | Paywalled |
| Reversible startup ON/OFF switches | Yes | Partial | Partial |
| Native Win32 RAM working-set trim | Yes (`EmptyWorkingSet`) | Yes | Placebo |
| Open source + GitHub Actions attestation | MIT + Provenance | Closed source | Closed source |

---

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Dashboard and mini bar</h3>
      <p>Dark and light Fluent themes, live CPU, RAM, disk, network RX/TX, and temperature telemetry, 60-second charts, 1-click PC Boost, and an always-on-top Floating Mini Bar.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Optimization, health check, and scheduler</h3>
      <p>Dry-run junk and browser cache cleaner (Chrome, Edge, Brave, Temp, Recycle Bin, Crash Dumps), Custom Cleanup Rules, Windows Task Scheduler maintenance, and exportable health reports.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Storage and apps</h3>
      <p>Drill-down Disk Analyzer, Large File Finder, SHA-256 Duplicate File Finder, Downloads Analyzer, and Storage Sense toggle, plus an Installed Apps Uninstaller with Deep Leftover Scanner, reversible Startup switches, and Process Manager.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Security, Windows repair, and toolbox</h3>
      <p>Microsoft Defender status, scans, and signature updates, Firewall and Network Diagnostics, Taskbar Repair, DISM / SFC, and System Restore Points, plus Screenshot and Screen/Audio Recorder, Offline WinRT OCR, Scratchpad, Currency Converter, and Windows utilities.</p>
    </td>
  </tr>
</table>

---

## All 9 modules

<details open>
<summary><strong>Built-in modules in VoltCare</strong></summary>

| Module | What it does |
|---|---|
| 1. Dashboard | Dark and light Fluent overview, live CPU, RAM, disk, network RX/TX, and temperature telemetry, 60-second chart, 1-click PC Boost, and always-on-top Mini Floating Bar. |
| 2. PC Optimization | Dry-run junk and browser cache cleaner (Temp, Windows Temp, Recycle Bin, Crash Dumps, Chrome/Edge/Brave), native Win32 `EmptyWorkingSet` RAM boost, and offline Custom Cleanup Rules. |
| 3. Health Check | Audits junk files, startup load, pending Windows Update reboots, Windows Update service status, and system drive health, then exports a `.txt` report. |
| 4. Storage Management | Drill-down Disk Space Analyzer, Large File Finder, exact SHA-256 Duplicate File Finder, Downloads Folder Analyzer, and Windows Storage Sense integration. |
| 5. Application Management | Installed Apps list and Uninstaller with Deep Uninstall Leftover Scanner (restricted to AppData/ProgramData with confirmation), reversible Startup Apps toggles, and Process Manager with high-resource highlights. |
| 6. Security & Protection | Reads Microsoft Defender status (`Get-MpComputerStatus`), runs Quick/Full Scans and signature updates, shows Windows Firewall (Domain/Private/Public) and Update status, and runs network latency/jitter diagnostics. |
| 7. Windows Repair | Taskbar Repair (`explorer.exe` refresh), Restore Default Apps, DISM `/CheckHealth`, SFC `/scannow`, Flush DNS, Reset Winsock, and System Restore Point viewer and creator. |
| 8. Toolbox | Screenshot tool, screen and audio recorder, offline WinRT clipboard OCR, scratchpad, offline currency converter, calculator, weather, floating mini bar, and Windows utilities (`taskmgr`, `resmon`, `cleanmgr`, `services`, `devmgmt`). |
| 9. Logs & Schedule | Windows Task Scheduler automatic maintenance (`Daily`, `Weekly`, `Monthly`) and timestamped operation logs with `.txt` export. |

</details>

---

## Safety guarantees

> [!IMPORTANT]
> - **Offline:** Zero network calls, telemetry, or ads.
> - **Symlink and reparse point protection:** Junk scanning and disk sizing never follow symlinks or Windows reparse points.
> - **Protected OS processes:** Critical Windows processes (`System`, `Registry`, `Memory Compression`, `smss.exe`, `csrss.exe`, `wininit.exe`, `services.exe`, `lsass.exe`, `winlogon.exe`, and `voltcare.exe` itself) are protected from RAM trimming and termination.

---

## Verified builds and checksums (`v3.0.0`)

Releases are compiled on GitHub Actions (`windows-latest`), pass `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, and `cargo test --workspace`, and are attested via `actions/attest-build-provenance`.

| Asset | SHA-256 (`v3.0.0`) |
|---|---|
| [`VoltCare-v3.0.0-Windows-x64.zip`](https://github.com/YounesBDz/voltcare/releases/download/v3.0.0/VoltCare-v3.0.0-Windows-x64.zip) | `f7825d5757cfc24b74458d815bca2a57fb6de328ae2da8aba32c952a54a32718` |
| [`voltcare.exe`](https://github.com/YounesBDz/voltcare/releases/download/v3.0.0/voltcare.exe) | `0cbcb7ee554b0e722bd0e40aae677ec7332f3fa5b2851391e3cb0cdf302c76fe` |

Verify provenance and hash locally with GitHub CLI:

```powershell
gh attestation verify .\voltcare.exe --repo YounesBDz/voltcare
Get-FileHash .\voltcare.exe -Algorithm SHA256
```

---

## Build from source

Requires Windows 10/11 (`x86_64`), [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`), and Visual Studio C++ Build Tools.

```powershell
git clone https://github.com/YounesBDz/voltcare.git
cd voltcare
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo build --release -p voltcare
```

The standalone portable binary is built at `target/release/voltcare.exe`.

---

## Links

- Companion app: [VoltOpt](https://github.com/YounesBDz/voltopt) (Pure Rust offline gaming laptop optimizer)
- Project docs: [CHANGELOG.md](CHANGELOG.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md) · [MIT License](LICENSE) · [Wiki](docs/Home.md)

---

<div align="center">
  Built with Rust and Tauri v2 by <a href="https://github.com/YounesBDz">YounesBDz</a> · <a href="LICENSE">MIT License</a>
</div>
