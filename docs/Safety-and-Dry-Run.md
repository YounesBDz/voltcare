# Safety & Dry-Run Guarantee

VoltCare is designed so you can run inspection commands without fear of accidental data loss:

1. **Dry-Run by Default:** `voltcare clean` and `voltcare boost` are read-only previews unless you explicitly pass `--apply`.
2. **Fixed Safe Junk Scope:** `clean` only walks `user-temp`, `system-temp`, `recycle-bin`, `chrome-cache`, and `edge-cache`, and only deletes regular files (never recursive directory removal).
3. **Symlink & Reparse Point Protection:** Symlinks and Windows reparse points are never followed or deleted by `clean` or `disk`.
4. **Protected OS Processes:** `boost` automatically skips `System`, `System Idle Process`, `Registry`, `Memory Compression`, `Secure System`, `smss.exe`, `csrss.exe`, `wininit.exe`, `services.exe`, `lsass.exe`, `winlogon.exe`, and `voltcare` itself.
5. **Reversible Startup Toggles:** `startup disable <id>` renames registry values with `voltcare-disabled:` and Startup folder items with `.voltcare-disabled` so `startup enable <id>` restores them cleanly.
