# JSON Output Schema

Pass `--json` before any subcommand for stable, 2-space-indented UTF-8 JSON output (with fixed field order). Errors always print `error: <message>` to `stderr` with empty `stdout`.

## `voltcare --json scan`
```json
{
  "memory": { "total_bytes": 17179869184, "used_bytes": 8589934592, "used_percent": 50 },
  "disks": [ { "mount": "C:\\", "total_bytes": 536870912000, "free_bytes": 107374182400, "free_percent": 20 } ],
  "junk": { "files": 12, "bytes": 409600 },
  "startup": { "total": 6, "enabled": 4, "disabled": 2 },
  "top_processes": [ { "pid": 1200, "name": "chrome.exe", "memory_bytes": 524288000 } ]
}
```

## `voltcare --json clean [--apply]`
```json
{
  "dry_run": true,
  "total_files": 1,
  "total_bytes": 512,
  "deleted_files": 0,
  "deleted_bytes": 0,
  "files": [
    { "category": "user-temp", "path": "Users/User/AppData/Local/Temp/a.tmp", "bytes": 512, "deleted": false }
  ]
}
```

## `voltcare --json disk [path]`
```json
{
  "path": "C:/Users",
  "total_files": 42,
  "total_bytes": 1048576,
  "entries": [
    { "name": "Temp", "bytes": 1048576, "is_dir": true }
  ]
}
```
