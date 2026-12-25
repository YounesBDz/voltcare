# Changelog

All notable changes to **VoltCare** are documented here.

## [v1.0.0] — Initial Release

- **PC Health Scan (`voltcare scan`):** Reports memory usage, disk free space, junk totals across 5 Windows categories, startup entry counts, and top 3 memory-consuming processes.
- **Safe Dry-Run Junk Cleaner (`voltcare clean [--apply]`):** Scans `user-temp`, `system-temp`, `recycle-bin`, `chrome-cache`, and `edge-cache`; previews files by default and deletes only with `--apply` while skipping symlinks/reparse points.
- **Reversible Startup Manager (`voltcare startup [list|disable|enable]`):** Reads and toggles `hkcu-run`, `hklm-run`, `user-startup`, and `common-startup` entries using reversible `voltcare-disabled` markers.
- **Native Win32 Memory Boost (`voltcare boost [--apply]`):** Trims non-system process working sets via `OpenProcess` + `EmptyWorkingSet` (dry-run by default).
- **Process & Disk Utilities (`voltcare processes [--top N | kill <pid>]`, `voltcare disk [path]`):** Sorted process listing, safe PID termination, and recursive immediate-child disk sizing.
- **Machine-Readable `--json` & Deterministic `--root <DIR>` Sandbox Mode:** Stable JSON output on every command, 56 Rust unit tests, and GitHub Actions Verified Build provenance.
