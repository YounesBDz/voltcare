<div align="center">

<a href="https://github.com/YounesBDz/voltcare/releases/latest">
  <img src="assets/hero-banner.svg" width="100%" alt="VoltCare — Offline Windows PC Manager Desktop App" />
</a>

<br /><br />

<a href="https://github.com/YounesBDz/voltcare/releases/latest">
  <img src="assets/get-it-on-github.svg" height="54" alt="Get it on GitHub Releases" />
</a>
&nbsp;&nbsp;
<a href="https://github.com/YounesBDz/voltcare/releases/download/v2.0.0/VoltCare-v2.0.0-Windows-x64.zip">
  <img src="assets/download-zip.svg" height="54" alt="Download Portable VoltCare ZIP" />
</a>

<br /><br />

![Engine: Rust](https://img.shields.io/badge/engine-Rust-dea584?style=flat&logo=rust&logoColor=white&labelColor=1E293B)
![UI: Tauri v2](https://img.shields.io/badge/UI-Tauri%20v2%20%C2%B7%20WebView2-24C8DB?style=flat&logo=tauri&logoColor=white&labelColor=1E293B)
![OS: Windows 10 / 11](https://img.shields.io/badge/OS-Windows%2010%20%2F%2011-0078D6?style=flat&logo=windows11&logoColor=white&labelColor=1E293B)
![Mode: 100% Offline](https://img.shields.io/badge/mode-100%25%20Offline-10B981?style=flat&labelColor=1E293B)
[![License: MIT](https://img.shields.io/badge/license-MIT-3B82F6?style=flat&logo=opensourceinitiative&logoColor=white&labelColor=1E293B)](LICENSE)

[![Release: v2.0.0](https://img.shields.io/badge/release-v2.0.0-F59E0B?style=flat&logo=github&logoColor=white&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/releases/tag/v2.0.0)
[![Build: GitHub Attested](https://img.shields.io/badge/build-Verified%20Provenance-10B981?style=flat&logo=githubactions&logoColor=white&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/actions)
[![Stars](https://img.shields.io/github/stars/YounesBDz/voltcare?style=flat&color=10B981&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/stargazers)
[![Downloads](https://img.shields.io/github/downloads/YounesBDz/voltcare/total?style=flat&color=38BDF8&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/releases)

<br />

[Why VoltCare](#why-voltcare) · [Core Features](#core-features) · [Safety Guarantees](#safety-guarantees) · [Verified Builds](#verified-builds--checksums-v200) · [Build](#build-from-source) · [Wiki](docs/Home.md)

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
      <h3>Live PC Health Dashboard</h3>
      <p>Real-time Health Score ring, live RAM pressure, CPU load, storage drive free-space bars, top memory-consuming processes, and 1-click <strong>Boost RAM Now</strong> &amp; <strong>Scan Junk Files</strong> actions.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Safe Junk Cleaner (Preview First)</h3>
      <p>Scans 5 safe Windows locations (<code>User Temp</code>, <code>Windows Temp</code>, <code>Recycle Bin</code>, <code>Chrome Cache</code>, <code>Edge Cache</code>) with per-category checkboxes and largest-file preview. Never follows symlinks or deletes anything until you click <strong>Clean Selected Junk</strong>.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Reversible Startup Apps Manager</h3>
      <p>Lists all <code>HKCU Run</code>, <code>HKLM Run</code>, User Startup, and All Users Startup items with live <strong>ON/OFF switches</strong>. Disabling renames entries cleanly with reversible <code>voltcare-disabled</code> markers so you can re-enable anything in 1 click.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Processes, RAM Boost &amp; Disk Analyzer</h3>
      <p>Trim working sets of non-system apps via native Win32 <code>OpenProcess</code> + <code>EmptyWorkingSet</code>, search &amp; end runaway tasks safely, and drill down into drives or folders with the interactive <strong>Disk Usage Analyzer</strong>.</p>
    </td>
  </tr>
</table>

---

## Safety Guarantees

> [!IMPORTANT]
> - **100% Offline:** Zero network calls, zero telemetry, zero ads.
> - **Symlink & Reparse Point Protection:** Junk scanning and disk sizing never follow symlinks or Windows reparse points.
> - **Protected OS Processes:** Critical Windows processes (`System`, `Registry`, `Memory Compression`, `smss.exe`, `csrss.exe`, `wininit.exe`, `services.exe`, `lsass.exe`, `winlogon.exe`, and `voltcare.exe` itself) are always protected from RAM trimming and termination.

---

## Verified Builds & Checksums (`v2.0.0`)

Every official release is compiled directly on GitHub Actions (`windows-latest`), passes `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, and `cargo test --workspace`, and is cryptographically attested via **`actions/attest-build-provenance`**.

Download `voltcare.exe`, `VoltCare-v2.0.0-Windows-x64.zip`, and `SHA256SUMS.txt` from the [v2.0.0 Release page](https://github.com/YounesBDz/voltcare/releases/tag/v2.0.0), and verify locally:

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
