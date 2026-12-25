# voltcare

A Rust command-line tool for Windows 10/11, inspired by Microsoft PC Manager: check PC health,
clean junk files, manage startup entries, trim process working sets, inspect processes and analyze
disk usage. It runs two ways: **live mode** (default, probes the real Windows machine) and
**fixture mode** (`--root <DIR>`, reads a fake system rooted at a directory) so every behavior is
deterministic and testable.

## Plan

1. (done) Write this spec and the cases in `spec/cases/`; get the user's approval before writing the app.
2. CLI parser, fixture model (`system.json` + fake drive tree), shared formatting.
3. `scan`, `clean` (dry-run default, `--apply` deletes), text and JSON output.
4. `startup` list/disable/enable, `processes` list/kill, `boost` dry-run/`--apply`.
5. `disk` usage analyzer, `--help`, error handling and exit codes.
6. Live Windows probes (sysinfo, winreg, working-set trim) and Rust unit tests.
7. Run `rust-anything spec check` until done; report results.

## Decisions (from the spec questions)

- V1 scope: **all PC Manager features** the user picked — `scan`, `clean`, `startup`, `boost`,
  `processes`, `disk`.
- Destructive actions: **dry-run default, `--apply` to delete** (`clean`, `boost`); `startup
  disable/enable` and `processes kill` are explicit actions that take effect immediately.
- Output: **readable text by default, `--json` for stable machine-readable output**.
- Testability: **`--root <DIR>` fixture mode + live mode**. Every command works against either.
- Command surface: as listed below (`exit 0` ok, `1` runtime failure, `2` usage error).

## Inputs

### Command line

```
voltcare [--json] [--root <DIR>] <command> [arguments]

Commands:
  scan                        Health report: memory, disks, junk totals, startup counts, top 3 processes
  clean [--apply]             List junk files; delete them only with --apply
  startup [list]              List startup entries
  startup disable <id>        Disable a startup entry (reversible)
  startup enable <id>         Enable a disabled startup entry
  boost [--apply]             Show processes whose working sets can be trimmed; trim with --apply
  processes [--top N]         List processes by memory (default: all)
  processes kill <pid>        Terminate a process by PID
  disk [path]                 Disk usage by immediate child of path
  --help | -h                 Print usage and exit 0
```

- Global options (`--json`, `--root <DIR>`, repeatable) must come **before** the command.
- `--json` may appear on any command; it changes stdout to the JSON documents described below.
- `--top N`: N is an integer >= 1. Without `--top`, all processes are listed.
- `disk` default path: the current directory in live mode, the fixture root in fixture mode.
  A given relative path is resolved against the current directory.
- Unknown flags/extra arguments are usage errors (exit 2).

### Fixture mode (`--root <DIR>`)

`<DIR>` is required to be an existing directory (exit 1 if not). It mimics a drive root and holds:

```
<root>/system.json
<root>/Users/User/AppData/Local/Temp/                                   user-temp junk
<root>/Windows/Temp/                                                    system-temp junk
<root>/$Recycle.Bin/                                                    recycle-bin junk
<root>/Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache/  chrome-cache junk
<root>/Users/User/AppData/Local/Microsoft/Edge/User Data/Default/Cache/ edge-cache junk
```

`system.json` (required; unknown, missing or mistyped fields, duplicate startup ids or unknown
`scope` values make it invalid, exit 1). Canonical formatting: 2-space indented JSON, fields in the
order below, trailing newline; fixture-mode writers (`startup disable/enable`,
`processes kill`) rewrite this file in canonical form.

```json
{
  "memory": { "total_bytes": 17179869184, "used_bytes": 8589934592 },
  "disks": [
    { "mount": "C:\\", "total_bytes": 536870912000, "free_bytes": 107374182400 }
  ],
  "processes": [
    { "pid": 1200, "name": "chrome.exe", "memory_bytes": 524288000 }
  ],
  "startup": [
    { "id": "spotify", "name": "Spotify", "command": "C:\\Program Files\\Spotify\\Spotify.exe", "scope": "hkcu-run", "enabled": true }
  ]
}
```

`scope` is one of `hkcu-run`, `hklm-run`, `user-startup`, `common-startup`.
A junk directory that does not exist counts as empty. Symlinks/reparse points are never followed
and are skipped by junk walking and disk sizing.

### Live mode (no `--root`)

Windows 10/11 only. Reads real system data:

- **Junk directories**: user temp (`%TEMP%`), system temp (`%SystemRoot%\Temp`), recycle bin
  (`<system drive>\$Recycle.Bin`), Chrome cache (`%LOCALAPPDATA%\Google\Chrome\User Data\Default\Cache`),
  Edge cache (`%LOCALAPPDATA%\Microsoft\Edge\User Data\Default\Cache`).
- **Memory, disks, processes**: collected with `sysinfo`.
- **Startup entries**: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (`hkcu-run`),
  `HKLM\Software\Microsoft\Windows\CurrentVersion\Run` (`hklm-run`), the user Startup folder
  (`user-startup`) and the common Startup folder (`common-startup`). Live ids are
  `<scope>:<value name>` (registry) or `<scope>:<file name>` (folder). `startup disable` renames
  the registry value to `voltcare-disabled:<name>` or the folder entry to
  `<name>.voltcare-disabled`; `startup enable` reverses that. Disabled items are listed with
  their original id/name and `enabled: false`. HKLM/common-startup changes may fail without
  administrator rights (runtime error, exit 1).
- **`startup` ordering**: sorted by `id` ascending (byte order).
- **`processes kill`**: terminates the real process; killing the tool itself is refused (exit 1).
- **`boost`**: trims working sets of candidate processes with the Windows API
  (`OpenProcess` + `EmptyWorkingSet`); processes that cannot be opened (system processes) are
  counted as `skipped` and are not an error.
- **`clean --apply`**: deletes the listed junk files; files that cannot be deleted are reported
  as skipped and make the exit code 1.

## Outputs

All list output is ordered deterministically; paths in output use `/` separators. Sizes use
binary units: bytes `< 1024` print as `<n> B`, otherwise one decimal place and the largest unit
in KiB/MiB/GiB/TiB that keeps the value `< 1024` (e.g. `512 B`, `1.0 KiB`, `500.0 MiB`,
`8.0 GiB`). Percentages are integers rounded half up; a zero total gives 0%. Every stdout line
ends with `\n`.

### Category order and sorting

- Junk categories in fixed order: `user-temp`, `system-temp`, `recycle-bin`, `chrome-cache`,
  `edge-cache`; files inside each category sorted by path ascending (recursive walk).
- Processes sorted by `memory_bytes` descending, ties by `pid` ascending. Scan shows the first 3
  as `top_processes`.
- Startup entries sorted by `id` ascending.
- Disk entries sorted by `bytes` descending, ties by `name` ascending.

### `scan`

Text (lists are omitted when empty, replaced by `none`):

```
PC Health Report
Memory: <used> used of <total> (<used_percent>%)
Disks:
  <mount>: <free> free of <total> (<free_percent>% free)
Junk files: <n> file(s), <bytes>
Startup entries: <total> (<enabled> enabled, <disabled> disabled)
Top processes (top 3 of <total>):
  <name> (<pid>) <memory>
```

`Top processes (top 3 of N):` becomes `Top processes (N):` when N <= 3, and `Top processes: none`
when there are no processes. `Disks:` with no disks prints `Disks: none`.

JSON (key order as shown):

```json
{
  "memory": { "total_bytes": 0, "used_bytes": 0, "used_percent": 0 },
  "disks": [ { "mount": "", "total_bytes": 0, "free_bytes": 0, "free_percent": 0 } ],
  "junk": { "files": 0, "bytes": 0 },
  "startup": { "total": 0, "enabled": 0, "disabled": 0 },
  "top_processes": [ { "pid": 0, "name": "", "memory_bytes": 0 } ]
}
```

### `clean [--apply]`

Without `--apply` nothing is touched:

```
Dry run: <n> junk file(s), <bytes>. Pass --apply to delete.
  <category>: <path> (<bytes>)
```

With no junk files the only line is `No junk files found.` (both with and without `--apply`).

With `--apply`:

```
Deleted <n> junk file(s), <bytes>.
  <category>: <path> (<bytes>)
```

The banner counts only successful deletions and is followed by one line per deleted file. If
some deletions failed, the deleted lines come first, then `Skipped <n> junk file(s):` and one
`  <category>: <path> (<reason>)` line per failure, and the exit code is 1. With no failures the
exit code is 0. Text placeholders written as `<bytes>`/`<memory>`/`<candidate_bytes>` are
human-readable sizes formatted as described above; JSON fields stay numeric (`*_bytes`).

JSON:

```json
{
  "dry_run": true,
  "total_files": 0,
  "total_bytes": 0,
  "deleted_files": 0,
  "deleted_bytes": 0,
  "files": [
    { "category": "user-temp", "path": "", "bytes": 0, "deleted": false }
  ]
}
```

`error` (string) is added to a file entry only when its deletion failed. `deleted_files` and
`deleted_bytes` count only successful deletions (`0` in dry-run). With no junk files, `files` is
`[]`.

### `startup`

`startup` with no argument is the same as `startup list`.

Text:

```
Startup entries (<total>):
  <id>: <enabled|disabled> | <name> | <command> | <scope>
```

JSON:

```json
{
  "total": 0, "enabled": 0, "disabled": 0,
  "entries": [ { "id": "", "name": "", "command": "", "scope": "", "enabled": true } ]
}
```

`startup disable <id>` / `startup enable <id>`:

- changed: `Disabled startup entry '<id>'.` / `Enabled startup entry '<id>'.` (exit 0)
- already in that state: `Startup entry '<id>' is already disabled.` / `... already enabled.`
  (exit 0, the fixture file is not rewritten)
- unknown id: exit 1, stderr `error: startup entry not found: <id>`

JSON:

```json
{ "id": "", "enabled": false, "changed": true }
```

### `boost [--apply]`

Candidates are processes whose name is not in the protected set (case-insensitive):
`system`, `system idle process`, `registry`, `memory compression`, `secure system`, `smss.exe`,
`csrss.exe`, `wininit.exe`, `services.exe`, `lsass.exe`, `winlogon.exe`; the tool's own process is
never a candidate in live mode. Order: memory descending, pid ascending, same as `processes`.

Without `--apply` (dry run, nothing is changed):

```
Dry run: <candidate_count> processes can have working sets trimmed (up to <candidate_bytes>). Pass --apply to trim.
  <name> (<pid>) <memory>
```

With `--apply`:

```
Trimmed <trimmed> processes (working sets up to <candidate_bytes>).
  <name> (<pid>) <memory>
```

If `skipped > 0`, one extra line `Skipped <skipped> processes.` follows the banner. The process
lines always list the candidates. Exit 0 unless enumeration failed. Fixture mode trims all
candidates (`trimmed = candidate_count`, `skipped = 0`) without touching any real process.

JSON:

```json
{
  "dry_run": true,
  "candidate_count": 0,
  "candidate_bytes": 0,
  "trimmed": 0,
  "skipped": 0,
  "processes": [ { "pid": 0, "name": "", "memory_bytes": 0 } ]
}
```

### `processes [--top N]`

Text, all processes: `Processes (<total>):`. With `--top N`: `Processes (top <shown> of <total>):`.
With `--top N` where `N >= total` it prints `Processes (top <total> of <total>):` — always the
`(top <shown> of <total>)` header when `--top` is given. Each line:
`  <name> (<pid>) <memory>` (human-readable size).

JSON: `{ "total": 0, "processes": [ { "pid": 0, "name": "", "memory_bytes": 0 } ] }`
(`total` is the full count, `processes` is limited by `--top`).

`processes kill <pid>`:

- success: text `Killed process <name> (<pid>).`; JSON `{ "pid": 0, "name": "", "killed": true }`;
  fixture mode removes the process from `system.json` and rewrites it canonically.
- unknown pid: exit 1, stderr `error: process not found: <pid>`.
- live mode failures (e.g. access denied, or own PID): exit 1, stderr
  `error: failed to kill process <pid>: <reason>` / `error: cannot kill the voltcare process itself`.

### `disk [path]`

Text:

```
Disk usage for <path> (<n> file(s), <total_bytes>):
  <name>  <bytes>
```

One line per immediate child (directories: recursive total of regular files; files: their own
size; symlinks/reparse points skipped). Unreadable entries are skipped silently. JSON:

```json
{
  "path": "", "total_files": 0, "total_bytes": 0,
  "entries": [ { "name": "", "bytes": 0, "is_dir": true } ]
}
```

### JSON formatting

Pretty-printed with 2 spaces of indentation, struct field order as listed above, UTF-8 kept as-is
(no `\u` escaping of non-ASCII), one trailing newline. Errors never print JSON; they go to stderr.

### `--help`

Prints the usage text to stdout and exits 0 (exact text pinned by the `help` case).

## Errors

Errors print one line to stderr, `error: <message>`, with nothing on stdout.

Usage errors (exit 2):

- no command: `error: missing command`
- unknown command: `error: unknown command: <cmd>`
- unknown flag or extra argument: `error: unexpected argument: <arg>`
- option missing its value: `error: option requires a value: --root` (or `--top`)
- bad `--top`: `error: invalid --top value: <value>` (must be an integer >= 1)
- bad pid: `error: invalid pid: <value>`
- missing startup id: `error: missing startup entry id`
- missing pid: `error: missing pid`
- duplicate/extra subcommand argument: `error: unexpected argument: <arg>`

Runtime errors (exit 1):

- `error: fixture root is not a directory: <dir>`
- `error: cannot read fixture system file: <root>/system.json` (missing or unreadable)
- `error: invalid fixture system file: <root>/system.json` (bad JSON, unknown/missing fields,
  duplicate startup id, unknown scope)
- `error: startup entry not found: <id>`
- `error: process not found: <pid>`
- `error: path not found: <path>` (disk path does not exist)
- `error: not a directory: <path>` (disk path is not a directory)
- live-mode failures (kill, startup write, live unsupported platform) as described above.

Cases cover usage errors, missing root, missing/invalid fixture file, missing entries and paths;
live-mode and deletion-failure paths are covered by Rust unit tests.

## Out of scope

- No GUI, no tray icon, no background service, no scheduled scans, no network access.
- No antivirus/security-center features, browser protection, popup blocker, or Windows Update.
- No real disk defragmentation, registry cleaning, driver updates, or uninstall manager.
- No deleting files outside the fixed junk categories; no recursive removal of directories
  (only listed regular files are deleted); symlinks/reparse points are never followed or deleted.
- No dry-run for `startup disable/enable` or `processes kill`.
- Windows 10/11 only for live mode; fixture mode is OS-independent. No non-Windows live probing.
- No config files, no localization (English only), no `--version` flag.
- Formatting beyond the pinned cases (colors, paging, progress bars) is not part of v1.

## Open questions

- [x] Which features should v1 include? All PC Manager features: scan, clean, startup manager, memory boost/trim working sets, process manager (list + kill), disk usage analyzer.
- [x] How are destructive actions gated? Dry-run default with `--apply` to delete for `clean` and `boost`; `startup disable/enable` and `processes kill` take effect immediately.
- [x] What output formats? Readable text by default; `--json` for machine-readable output.
- [x] How is live system data tested? `--root <DIR>` fixture mode (fake drive tree + `system.json`) plus live Windows mode; cases run in fixture mode, logic unit-tested.
- [x] Exact command surface and exit codes? As listed in Inputs/Errors: exit 0 ok, 1 runtime failure, 2 usage error.
