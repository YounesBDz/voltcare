# Commands Reference

```text
voltcare [--json] [--root <DIR>] <command> [arguments]
```

## Global Flags (must come before `<command>`)

- `--json` — Print deterministic, 2-space-indented UTF-8 JSON to stdout.
- `--root <DIR>` — Run in deterministic fixture mode against a fake drive directory (`<DIR>/system.json`).
- `-h`, `--help` — Print usage and exit `0`.

## Subcommands

### `voltcare scan`
Prints a complete health summary: RAM usage, free disk space per volume, junk totals across all 5 categories, startup counts, and the top 3 memory-consuming processes.

### `voltcare clean [--apply]`
Lists junk files across `user-temp`, `system-temp`, `recycle-bin`, `chrome-cache`, and `edge-cache`. Without `--apply`, nothing is deleted.

### `voltcare startup [list | disable <id> | enable <id>]`
Lists or toggles startup entries across `hkcu-run`, `hklm-run`, `user-startup`, and `common-startup`.

### `voltcare boost [--apply]`
Lists non-system processes eligible for working-set trimming. With `--apply`, calls Win32 `OpenProcess` + `EmptyWorkingSet` to reclaim memory.

### `voltcare processes [--top N | kill <pid>]`
Lists processes sorted by memory descending (`--top N` limits output) or terminates a specific PID.

### `voltcare disk [path]`
Reports recursive file count and byte size for every immediate child of `path` (defaults to current directory in live mode, or fixture root in `--root` mode).
