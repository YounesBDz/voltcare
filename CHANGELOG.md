# Changelog

All notable changes to **VoltCare** are documented here.

## [v3.0.0] — Complete Microsoft PC Manager Alternative (Fluent Design)

- **Windows 11 Fluent Design (Dark & Light Themes)** + always-on-top **Mini Floating Toolbar** mode.
- **Dashboard:** Real-time CPU, RAM, Disk, live Network RX/TX throughput, System Temperature, 60-second live Canvas charts, intelligent recommendations, and 1-click PC Boost.
- **PC Optimization & Scheduler:** Safe junk & browser cache cleaner (Chrome/Edge/Brave/CrashDumps), **Custom Cleanup Rules**, and **Windows Task Scheduler** automatic maintenance.
- **Health Check:** Full system audit (junk, startup impact, pending reboot, Windows Update service, storage) with `.txt` report export.
- **Storage Management:** Disk Analyzer, Large File Finder, exact **SHA-256 Duplicate File Finder**, Downloads Analyzer, and Windows Storage Sense integration.
- **Application Management:** Installed Apps list with Uninstaller + **Deep Uninstall Leftover Scanner**, reversible Startup Manager, and Process Manager with High-Resource highlighting.
- **Security & Windows Repair:** Microsoft Defender status/scans/updates, Firewall status, Network Latency Diagnostics, Taskbar Repair, DISM `/CheckHealth`, SFC `/scannow`, Winsock/DNS flush, and **System Restore Points**.
- **Toolbox:** Screenshot, Screen & Audio Recorder, **Offline WinRT Clipboard OCR**, Scratchpad, Offline Currency Converter, Calculator, Weather, and Windows Admin Utilities.

## [v2.0.0] — Full Desktop GUI App (Rust + Tauri v2)

- Rebuilt **VoltCare** from scratch as a native **Windows 10/11 Desktop App** (Rust + Tauri v2 + embedded WebView2 UI) — double-click `voltcare.exe` directly with zero terminal flash.
- **Health Dashboard:** Live Health Score ring, real-time RAM/CPU/Drive cards, top memory processes, and 1-click **Boost RAM Now** & **Scan Junk Files** buttons.
- **Safe Junk Cleaner:** Per-category checkboxes (`User Temp`, `Windows Temp`, `Recycle Bin`, `Chrome Cache`, `Edge Cache`), largest-file preview, symlink protection, and explicit **Clean Selected Junk** action.
- **Reversible Startup Apps Manager:** Searchable list of `HKCU Run`, `HKLM Run`, User Startup, and Common Startup entries with live ON/OFF toggle switches.
- **Processes & Native Win32 RAM Boost:** Live process table with safe **End Task** and 1-click `EmptyWorkingSet` RAM trimming (protected OS processes automatically excluded).
- **Interactive Disk Usage Analyzer:** Quick drive/folder pills, percentage bars, and click-to-drill-down folder navigation.
- Custom emerald/cyan Shield-Bolt app icon, embedded PE metadata (`YounesBDz`, MIT), Administrator status pill + **Relaunch as Admin**, and clickable `YounesBDz/voltcare` sidebar link.

## [v1.0.0] — Initial CLI Prototype

- Initial Rust CLI implementation for Windows PC health scanning, junk cleanup, startup toggling, RAM boost, process listing, and disk sizing.
