<div align="center">

<a href="https://github.com/YounesBDz/voltcare/releases/latest">
  <img src="assets/hero-banner.svg" width="100%" alt="VoltCare — Fast, 100% Offline Windows PC Manager CLI in Rust" />
</a>

<br /><br />

<a href="https://github.com/YounesBDz/voltcare/releases/latest">
  <img src="assets/get-it-on-github.svg" height="54" alt="Get it on GitHub Releases" />
</a>
&nbsp;&nbsp;
<a href="https://github.com/YounesBDz/voltcare/releases/download/v1.0.0/VoltCare-v1.0.0-Windows-x64.zip">
  <img src="assets/download-zip.svg" height="54" alt="Download Portable VoltCare ZIP" />
</a>

<br /><br />

![Engine: Rust](https://img.shields.io/badge/engine-Rust-dea584?style=flat&logo=rust&logoColor=white&labelColor=1E293B)
![OS: Windows 10 / 11](https://img.shields.io/badge/OS-Windows%2010%20%2F%2011-0078D6?style=flat&logo=windows11&logoColor=white&labelColor=1E293B)
![Mode: 100% Offline](https://img.shields.io/badge/mode-100%25%20Offline-10B981?style=flat&labelColor=1E293B)
[![License: MIT](https://img.shields.io/badge/license-MIT-3B82F6?style=flat&logo=opensourceinitiative&logoColor=white&labelColor=1E293B)](LICENSE)

[![Release: v1.0.0](https://img.shields.io/badge/release-v1.0.0-F59E0B?style=flat&logo=github&logoColor=white&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/releases/tag/v1.0.0)
[![Build: GitHub Attested](https://img.shields.io/badge/build-Verified%20Provenance-10B981?style=flat&logo=githubactions&logoColor=white&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/actions)
[![Stars](https://img.shields.io/github/stars/YounesBDz/voltcare?style=flat&color=10B981&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/stargazers)
[![Downloads](https://img.shields.io/github/downloads/YounesBDz/voltcare/total?style=flat&color=38BDF8&labelColor=1E293B)](https://github.com/YounesBDz/voltcare/releases)

<br />

[Preview](#cli-preview) · [Why VoltCare](#why-voltcare) · [Highlights](#core-highlights) · [Commands](#command-reference) · [Safety](#safety--dry-run-guarantee) · [Verified Builds](#verified-builds--checksums-v100) · [Build](#build-from-source) · [Wiki](docs/Home.md)

</div>

---

## CLI Preview

<div align="center">
  <img src="assets/cli-preview.svg" width="100%" alt="VoltCare CLI Output Preview" />
</div>

<br />

> [!TIP]
> **Single portable `.exe`. Zero background service. Zero internet required.**  
> Companion CLI to **[VoltOpt](https://github.com/YounesBDz/voltopt)** — built spec-first in pure Rust for instant Windows 10/11 health checks, safe dry-run junk cleanup, reversible startup control, RAM working-set trimming, process control, and disk usage analysis.

---

## Why VoltCare?

| Capability | **VoltCare** | Microsoft PC Manager | Commercial "PC Cleaners" |
|---|:---:|:---:|:---:|
| **100% Offline & Zero Telemetry** | Yes | No | No |
| **Zero Background Service / Tray Bloat** | Single CLI `.exe` | Always-running service | Always-running + ads |
| **Dry-Run by Default (`--apply` to act)** | Always | No | No |
| **Scriptable `--json` Output** | Every Command | No | No |
| **Reversible Startup Disable / Enable** | Yes | Partial | Partial |
| **Deterministic `--root` Sandbox Mode** | Built-in | No | No |
| **Open-Source + Verified GitHub Actions Build** | MIT + Provenance | Closed Source | Closed Source |

---

## Core Highlights

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Instant Health Scan &amp; Disk Analyzer</h3>
      <p>Run <code>voltcare scan</code> for a full snapshot of RAM pressure, free disk space, junk file totals across 5 Windows locations, startup counts, and top memory-hungry processes. Use <code>voltcare disk [path]</code> to pinpoint large folders immediately.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Safe Dry-Run Junk Cleaner</h3>
      <p>Targets only 5 safe categories (<code>user-temp</code>, <code>system-temp</code>, <code>recycle-bin</code>, <code>chrome-cache</code>, <code>edge-cache</code>). Never follows symlinks or reparse points, never deletes directories recursively, and previews every file unless you pass <code>--apply</code>.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Reversible Startup &amp; Process Control</h3>
      <p>Inspect and toggle <code>HKCU Run</code>, <code>HKLM Run</code>, User Startup, and Common Startup entries cleanly with reversible markers. List processes sorted by memory (<code>--top N</code>) and terminate runaway PIDs safely (refuses to kill itself).</p>
    </td>
    <td width="50%" valign="top">
      <h3>Native Win32 Memory Boost</h3>
      <p>Trims process working sets via native <code>windows-sys</code> (<code>OpenProcess</code> + <code>EmptyWorkingSet</code>), automatically protecting critical Windows kernel/system processes (<code>lsass.exe</code>, <code>csrss.exe</code>, <code>smss.exe</code>, etc.) and dry-running by default.</p>
    </td>
  </tr>
</table>

---

## Command Reference

```text
voltcare [--json] [--root <DIR>] <command> [arguments]
```

<details open>
<summary><strong>All 6 Commands &amp; Flags</strong></summary>

| Command | Description | Default Behavior |
|---|---|---|
| `voltcare scan` | PC health report: memory, disks, junk totals, startup counts, top 3 processes. | Read-only |
| `voltcare clean [--apply]` | Scans `user-temp`, `system-temp`, `recycle-bin`, `chrome-cache`, `edge-cache`. | **Dry-run** (`--apply` deletes) |
| `voltcare startup [list]` | Lists startup entries across `hkcu-run`, `hklm-run`, `user-startup`, `common-startup`. | Read-only |
| `voltcare startup disable <id>` | Disables a startup entry cleanly (reversible with `startup enable <id>`). | Reversible |
| `voltcare startup enable <id>` | Re-enables a previously disabled startup entry. | Reversible |
| `voltcare boost [--apply]` | Trims working sets of non-system processes using Win32 `EmptyWorkingSet`. | **Dry-run** (`--apply` trims) |
| `voltcare processes [--top N]` | Lists processes sorted by memory descending (optional `--top N` limit). | Read-only |
| `voltcare processes kill <pid>` | Terminates a process by PID (refuses to terminate `voltcare` itself). | Explicit |
| `voltcare disk [path]` | Recursive size summary for each immediate child of `path`. | Read-only |

**Global Options (before the command):**
- `--json` — Pretty-printed, deterministic JSON output with stable key order.
- `--root <DIR>` — Deterministic fixture/sandbox mode (OS-independent testing against a fake drive directory).
- `-h`, `--help` — Print usage and exit `0`.

**Exit Codes:** `0` = success · `1` = runtime error (missing path, access denied, partial delete skip) · `2` = CLI usage error.

</details>

---

## Safety & Dry-Run Guarantee

> [!IMPORTANT]
> - **`clean` and `boost` never modify anything without `--apply`.**
> - **Symlinks & reparse points are never followed or deleted** during junk scanning or disk sizing.
> - **Protected OS processes** (`System`, `Registry`, `Memory Compression`, `smss.exe`, `csrss.exe`, `wininit.exe`, `services.exe`, `lsass.exe`, `winlogon.exe`, and `voltcare` itself) are always excluded from `boost`.
> - **Startup disable is 100% reversible:** registry values are renamed with `voltcare-disabled:` and startup folder files with `.voltcare-disabled`, restored verbatim by `voltcare startup enable <id>`.

---

## Verified Builds & Checksums (`v1.0.0`)

Every official release is compiled directly on GitHub Actions (`windows-latest`), passes `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, and `cargo test --workspace` (56 unit tests), and is cryptographically attested via **`actions/attest-build-provenance`**.

Download `voltcare.exe`, `VoltCare-v1.0.0-Windows-x64.zip`, and `SHA256SUMS.txt` from the [v1.0.0 Release page](https://github.com/YounesBDz/voltcare/releases/tag/v1.0.0), and verify locally:

```powershell
gh attestation verify .\voltcare.exe --repo YounesBDz/voltcare
Get-FileHash .\voltcare.exe -Algorithm SHA256
```

---

## Build from Source

**Prerequisites:** Windows 10/11 (`x86_64`), [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`).

```powershell
git clone https://github.com/YounesBDz/voltcare.git
cd voltcare
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo build --release
```

The standalone portable binary is built at **`target/release/voltcare.exe`**.

---

## Documentation & Ecosystem

- **Companion App:** **[VoltOpt](https://github.com/YounesBDz/voltopt)** — Universal Offline Laptop Gaming Optimizer & Hardware Auditor (Rust + Tauri v2)
- **Wiki & Docs:** [Home](docs/Home.md) · [Commands Reference](docs/Commands-Reference.md) · [Safety & Dry-Run](docs/Safety-and-Dry-Run.md) · [JSON Output Schema](docs/JSON-Output-Schema.md) · [Specification](spec/SPEC.md)
- **Project Info:** [CHANGELOG.md](CHANGELOG.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md) · [MIT License](LICENSE)

---

<div align="center">

**Built with Rust by [YounesBDz](https://github.com/YounesBDz) · Licensed under [MIT](LICENSE)**  
If **VoltCare** helps keep your Windows machine fast and clean, consider giving the repo a **Star**!

</div>
