//! Command handlers: turn a parsed command plus a backend into stdout text and an exit code.

use std::io;
use std::path::PathBuf;

use serde::Serialize;

use crate::backend::{AppError, Backend};
use crate::cli::Command;
use crate::disk::{self, DiskEntry, DiskError};
use crate::format::{human_bytes, normalize_display, percent, plural};
use crate::junk::{self, JunkFile};
use crate::model::{ProcessInfo, StartupInfo};

/// Result of a successful run: what to print on stdout and the process exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub stdout: String,
    pub exit_code: i32,
}

impl Outcome {
    fn ok(stdout: String) -> Self {
        Self {
            stdout,
            exit_code: 0,
        }
    }

    fn with_code(stdout: String, exit_code: i32) -> Self {
        Self { stdout, exit_code }
    }
}

fn json_text<T: Serialize>(value: &T) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("serializing output cannot fail");
    text.push('\n');
    text
}

/// Processes that are never trimmed by `boost` (compared case-insensitively).
const PROTECTED_PROCESSES: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "winlogon.exe",
];

pub fn is_protected_process(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    PROTECTED_PROCESSES.contains(&lower.as_str())
}

fn process_line(process: &ProcessInfo) -> String {
    format!(
        "  {} ({}) {}",
        process.name,
        process.pid,
        human_bytes(process.memory_bytes)
    )
}

fn junk_line(file: &JunkFile) -> String {
    format!(
        "  {}: {} ({})",
        file.category.as_str(),
        file.display,
        human_bytes(file.bytes)
    )
}

/// Run a command against a backend.
pub fn execute(backend: &dyn Backend, command: &Command, json: bool) -> Result<Outcome, AppError> {
    match command {
        Command::Help => Ok(Outcome::ok(crate::cli::HELP.to_string())),
        Command::Scan => scan(backend, json),
        Command::Clean { apply } => clean(backend, *apply, json),
        Command::StartupList => startup_list(backend, json),
        Command::StartupSet { enable, id } => startup_set(backend, *enable, id, json),
        Command::Boost { apply } => boost(backend, *apply, json),
        Command::ProcessesList { top } => processes_list(backend, *top, json),
        Command::ProcessesKill { pid } => processes_kill(backend, *pid, json),
        Command::Disk { path } => disk_usage(backend, path.as_deref(), json),
    }
}

// ---------------------------------------------------------------- scan

#[derive(Serialize)]
struct ScanMemoryOut {
    total_bytes: u64,
    used_bytes: u64,
    used_percent: u64,
}

#[derive(Serialize)]
struct ScanDiskOut {
    mount: String,
    total_bytes: u64,
    free_bytes: u64,
    free_percent: u64,
}

#[derive(Serialize)]
struct ScanJunkOut {
    files: usize,
    bytes: u64,
}

#[derive(Serialize)]
struct ScanStartupOut {
    total: usize,
    enabled: usize,
    disabled: usize,
}

#[derive(Serialize)]
struct ScanReportOut {
    memory: ScanMemoryOut,
    disks: Vec<ScanDiskOut>,
    junk: ScanJunkOut,
    startup: ScanStartupOut,
    top_processes: Vec<ProcessInfo>,
}

fn scan(backend: &dyn Backend, json: bool) -> Result<Outcome, AppError> {
    let system = backend.system()?;
    let junk_files = junk::scan_junk(&backend.junk_dirs());
    let junk_count = junk_files.len();
    let junk_bytes: u64 = junk_files.iter().map(|file| file.bytes).sum();

    let used_percent = percent(system.memory.used_bytes, system.memory.total_bytes);
    let disks: Vec<ScanDiskOut> = system
        .disks
        .iter()
        .map(|disk| ScanDiskOut {
            mount: disk.mount.clone(),
            total_bytes: disk.total_bytes,
            free_bytes: disk.free_bytes,
            free_percent: percent(disk.free_bytes, disk.total_bytes),
        })
        .collect();
    let processes = system.sorted_processes();
    let startup_total = system.startup.len();
    let startup_enabled = system.startup.iter().filter(|entry| entry.enabled).count();
    let startup_disabled = startup_total - startup_enabled;
    let top_processes: Vec<ProcessInfo> = processes.iter().take(3).cloned().collect();

    if json {
        let report = ScanReportOut {
            memory: ScanMemoryOut {
                total_bytes: system.memory.total_bytes,
                used_bytes: system.memory.used_bytes,
                used_percent,
            },
            disks,
            junk: ScanJunkOut {
                files: junk_count,
                bytes: junk_bytes,
            },
            startup: ScanStartupOut {
                total: startup_total,
                enabled: startup_enabled,
                disabled: startup_disabled,
            },
            top_processes,
        };
        return Ok(Outcome::ok(json_text(&report)));
    }

    let mut out = String::new();
    out.push_str("PC Health Report\n");
    out.push_str(&format!(
        "Memory: {} used of {} ({}%)\n",
        human_bytes(system.memory.used_bytes),
        human_bytes(system.memory.total_bytes),
        used_percent
    ));
    if disks.is_empty() {
        out.push_str("Disks: none\n");
    } else {
        out.push_str("Disks:\n");
        for disk in &disks {
            out.push_str(&format!(
                "  {}: {} free of {} ({}% free)\n",
                disk.mount,
                human_bytes(disk.free_bytes),
                human_bytes(disk.total_bytes),
                disk.free_percent
            ));
        }
    }
    out.push_str(&format!(
        "Junk files: {} {}, {}\n",
        junk_count,
        plural(junk_count as u64, "file", "files"),
        human_bytes(junk_bytes)
    ));
    out.push_str(&format!(
        "Startup entries: {} ({} enabled, {} disabled)\n",
        startup_total, startup_enabled, startup_disabled
    ));
    if processes.is_empty() {
        out.push_str("Top processes: none\n");
    } else {
        if processes.len() <= 3 {
            out.push_str(&format!("Top processes ({}):\n", processes.len()));
        } else {
            out.push_str(&format!("Top processes (top 3 of {}):\n", processes.len()));
        }
        for process in &top_processes {
            out.push_str(&process_line(process));
            out.push('\n');
        }
    }
    Ok(Outcome::ok(out))
}

// ---------------------------------------------------------------- clean

#[derive(Serialize)]
struct CleanFileOut {
    category: &'static str,
    path: String,
    bytes: u64,
    deleted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize)]
struct CleanReportOut {
    dry_run: bool,
    total_files: usize,
    total_bytes: u64,
    deleted_files: usize,
    deleted_bytes: u64,
    files: Vec<CleanFileOut>,
}

fn clean(backend: &dyn Backend, apply: bool, json: bool) -> Result<Outcome, AppError> {
    clean_with(backend, apply, json, |file| {
        std::fs::remove_file(&file.path)
    })
}

fn clean_with<F>(
    backend: &dyn Backend,
    apply: bool,
    json: bool,
    mut deleter: F,
) -> Result<Outcome, AppError>
where
    F: FnMut(&JunkFile) -> io::Result<()>,
{
    let files = junk::scan_junk(&backend.junk_dirs());
    let total_files = files.len();
    let total_bytes: u64 = files.iter().map(|file| file.bytes).sum();
    let outcomes: Vec<junk::DeleteOutcome> = if apply {
        junk::delete_files(&files, &mut deleter)
    } else {
        files
            .iter()
            .map(|_| junk::DeleteOutcome {
                deleted: false,
                error: None,
            })
            .collect()
    };
    let deleted_files = outcomes.iter().filter(|outcome| outcome.deleted).count();
    let deleted_bytes: u64 = files
        .iter()
        .zip(&outcomes)
        .filter(|(_, outcome)| outcome.deleted)
        .map(|(file, _)| file.bytes)
        .sum();
    let skipped: Vec<(&JunkFile, &str)> = files
        .iter()
        .zip(&outcomes)
        .filter(|(_, outcome)| !outcome.deleted)
        .filter_map(|(file, outcome)| outcome.error.as_deref().map(|reason| (file, reason)))
        .collect();
    let exit_code = if skipped.is_empty() { 0 } else { 1 };

    if json {
        let entries: Vec<CleanFileOut> = files
            .iter()
            .zip(&outcomes)
            .map(|(file, outcome)| CleanFileOut {
                category: file.category.as_str(),
                path: file.display.clone(),
                bytes: file.bytes,
                deleted: outcome.deleted,
                error: outcome.error.clone(),
            })
            .collect();
        let report = CleanReportOut {
            dry_run: !apply,
            total_files,
            total_bytes,
            deleted_files,
            deleted_bytes,
            files: entries,
        };
        return Ok(Outcome::with_code(json_text(&report), exit_code));
    }

    let mut out = String::new();
    if total_files == 0 {
        out.push_str("No junk files found.\n");
        return Ok(Outcome::ok(out));
    }
    if !apply {
        out.push_str(&format!(
            "Dry run: {} {}, {}. Pass --apply to delete.\n",
            total_files,
            plural(total_files as u64, "junk file", "junk files"),
            human_bytes(total_bytes)
        ));
        for file in &files {
            out.push_str(&junk_line(file));
            out.push('\n');
        }
        return Ok(Outcome::ok(out));
    }

    out.push_str(&format!(
        "Deleted {} {}, {}.\n",
        deleted_files,
        plural(deleted_files as u64, "junk file", "junk files"),
        human_bytes(deleted_bytes)
    ));
    for (file, outcome) in files.iter().zip(&outcomes) {
        if outcome.deleted {
            out.push_str(&junk_line(file));
            out.push('\n');
        }
    }
    if !skipped.is_empty() {
        out.push_str(&format!(
            "Skipped {} {}:\n",
            skipped.len(),
            plural(skipped.len() as u64, "junk file", "junk files")
        ));
        for (file, reason) in &skipped {
            out.push_str(&format!(
                "  {}: {} ({})\n",
                file.category.as_str(),
                file.display,
                reason
            ));
        }
    }
    Ok(Outcome::with_code(out, exit_code))
}

// ---------------------------------------------------------------- startup

#[derive(Serialize)]
struct StartupListOut {
    total: usize,
    enabled: usize,
    disabled: usize,
    entries: Vec<StartupInfo>,
}

fn startup_list(backend: &dyn Backend, json: bool) -> Result<Outcome, AppError> {
    let system = backend.system()?;
    let entries = system.sorted_startup();
    let total = entries.len();
    let enabled = entries.iter().filter(|entry| entry.enabled).count();
    let disabled = total - enabled;
    if json {
        let report = StartupListOut {
            total,
            enabled,
            disabled,
            entries,
        };
        return Ok(Outcome::ok(json_text(&report)));
    }
    let mut out = format!("Startup entries ({total}):\n");
    for entry in &entries {
        let state = if entry.enabled { "enabled" } else { "disabled" };
        out.push_str(&format!(
            "  {}: {} | {} | {} | {}\n",
            entry.id,
            state,
            entry.name,
            entry.command,
            entry.scope.as_str()
        ));
    }
    Ok(Outcome::ok(out))
}

#[derive(Serialize)]
struct StartupChangeOut {
    id: String,
    enabled: bool,
    changed: bool,
}

fn startup_set(
    backend: &dyn Backend,
    enable: bool,
    id: &str,
    json: bool,
) -> Result<Outcome, AppError> {
    let change = backend.set_startup(id, enable)?;
    if json {
        let report = StartupChangeOut {
            id: change.id,
            enabled: change.enabled,
            changed: change.changed,
        };
        return Ok(Outcome::ok(json_text(&report)));
    }
    let verb = if change.enabled {
        "Enabled"
    } else {
        "Disabled"
    };
    let text = if change.changed {
        format!("{verb} startup entry '{}'.\n", change.id)
    } else {
        let state = if change.enabled {
            "enabled"
        } else {
            "disabled"
        };
        format!("Startup entry '{}' is already {state}.\n", change.id)
    };
    Ok(Outcome::ok(text))
}

// ---------------------------------------------------------------- boost

#[derive(Serialize)]
struct BoostReportOut {
    dry_run: bool,
    candidate_count: usize,
    candidate_bytes: u64,
    trimmed: usize,
    skipped: usize,
    processes: Vec<ProcessInfo>,
}

fn boost(backend: &dyn Backend, apply: bool, json: bool) -> Result<Outcome, AppError> {
    let system = backend.system()?;
    let self_pid = backend.self_pid();
    let candidates: Vec<ProcessInfo> = system
        .sorted_processes()
        .into_iter()
        .filter(|process| !is_protected_process(&process.name))
        .filter(|process| Some(process.pid) != self_pid)
        .collect();
    let candidate_count = candidates.len();
    let candidate_bytes: u64 = candidates.iter().map(|process| process.memory_bytes).sum();
    let (trimmed, skipped) = if apply {
        let counts = backend.trim_processes(&candidates)?;
        (counts.trimmed, counts.skipped)
    } else {
        (0, 0)
    };

    if json {
        let report = BoostReportOut {
            dry_run: !apply,
            candidate_count,
            candidate_bytes,
            trimmed,
            skipped,
            processes: candidates,
        };
        return Ok(Outcome::ok(json_text(&report)));
    }

    let mut out = String::new();
    if apply {
        out.push_str(&format!(
            "Trimmed {} processes (working sets up to {}).\n",
            trimmed,
            human_bytes(candidate_bytes)
        ));
        if skipped > 0 {
            out.push_str(&format!("Skipped {skipped} processes.\n"));
        }
    } else {
        out.push_str(&format!(
            "Dry run: {} processes can have working sets trimmed (up to {}). Pass --apply to trim.\n",
            candidate_count,
            human_bytes(candidate_bytes)
        ));
    }
    for process in &candidates {
        out.push_str(&process_line(process));
        out.push('\n');
    }
    Ok(Outcome::ok(out))
}

// ---------------------------------------------------------------- processes

#[derive(Serialize)]
struct ProcessesOut {
    total: usize,
    processes: Vec<ProcessInfo>,
}

fn processes_list(
    backend: &dyn Backend,
    top: Option<usize>,
    json: bool,
) -> Result<Outcome, AppError> {
    let system = backend.system()?;
    let all = system.sorted_processes();
    let total = all.len();
    let limit = top.unwrap_or(total).min(total);
    let shown: Vec<ProcessInfo> = all.into_iter().take(limit).collect();

    if json {
        let report = ProcessesOut {
            total,
            processes: shown,
        };
        return Ok(Outcome::ok(json_text(&report)));
    }

    let mut out = match top {
        Some(_) => format!("Processes (top {} of {}):\n", shown.len(), total),
        None => format!("Processes ({total}):\n"),
    };
    for process in &shown {
        out.push_str(&process_line(process));
        out.push('\n');
    }
    Ok(Outcome::ok(out))
}

#[derive(Serialize)]
struct KillOut {
    pid: u32,
    name: String,
    killed: bool,
}

fn processes_kill(backend: &dyn Backend, pid: u32, json: bool) -> Result<Outcome, AppError> {
    let process = backend.kill_process(pid)?;
    if json {
        let report = KillOut {
            pid: process.pid,
            name: process.name,
            killed: true,
        };
        return Ok(Outcome::ok(json_text(&report)));
    }
    Ok(Outcome::ok(format!(
        "Killed process {} ({}).\n",
        process.name, process.pid
    )))
}

// ---------------------------------------------------------------- disk

#[derive(Serialize)]
struct DiskReportOut {
    path: String,
    total_files: u64,
    total_bytes: u64,
    entries: Vec<DiskEntry>,
}

fn disk_usage(backend: &dyn Backend, path: Option<&str>, json: bool) -> Result<Outcome, AppError> {
    let (actual, display): (PathBuf, String) = match path {
        Some(given) => (PathBuf::from(given), normalize_display(given)),
        None => backend.default_disk_dir()?,
    };
    let report = disk::analyze(&actual).map_err(|err| match err {
        DiskError::NotFound => AppError::runtime(format!("path not found: {display}")),
        DiskError::NotADirectory => AppError::runtime(format!("not a directory: {display}")),
    })?;

    if json {
        let output = DiskReportOut {
            path: display,
            total_files: report.total_files,
            total_bytes: report.total_bytes,
            entries: report.entries,
        };
        return Ok(Outcome::ok(json_text(&output)));
    }

    let files = report.total_files;
    let mut out = format!(
        "Disk usage for {} ({} {}, {}):\n",
        display,
        files,
        plural(files, "file", "files"),
        human_bytes(report.total_bytes)
    );
    for entry in &report.entries {
        out.push_str(&format!("  {}  {}\n", entry.name, human_bytes(entry.bytes)));
    }
    Ok(Outcome::ok(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{StartupChange, TrimCounts};
    use crate::junk::JunkCategory;
    use crate::model::{DiskInfo, MemoryInfo, StartupInfo, StartupScope, SystemInfo};
    use crate::testutil::TempDir;
    use std::cell::RefCell;
    use std::fs;
    use std::io::Write;

    /// Assert that the quoted keys appear in `text` in the given order (JSON field order).
    fn assert_key_order(text: &str, keys: &[&str]) {
        let mut cursor = 0;
        for key in keys {
            let needle = format!("\"{key}\"");
            let found = text[cursor..].find(&needle).unwrap_or_else(|| {
                panic!("key {needle} not found after offset {cursor} in:\n{text}")
            });
            cursor += found + needle.len();
        }
    }

    struct FakeBackend {
        system: RefCell<SystemInfo>,
        junk: Vec<(JunkCategory, PathBuf)>,
        self_pid: Option<u32>,
        trim: TrimCounts,
        disk_dir: (PathBuf, String),
    }

    impl FakeBackend {
        fn new(system: SystemInfo) -> Self {
            Self {
                system: RefCell::new(system),
                junk: Vec::new(),
                self_pid: None,
                trim: TrimCounts::default(),
                disk_dir: (PathBuf::from("fixture"), "fixture".into()),
            }
        }
    }

    impl Backend for FakeBackend {
        fn self_pid(&self) -> Option<u32> {
            self.self_pid
        }

        fn default_disk_dir(&self) -> Result<(PathBuf, String), AppError> {
            Ok(self.disk_dir.clone())
        }

        fn junk_dirs(&self) -> Vec<(JunkCategory, PathBuf)> {
            self.junk.clone()
        }

        fn system(&self) -> Result<SystemInfo, AppError> {
            Ok(self.system.borrow().clone())
        }

        fn set_startup(&self, id: &str, enabled: bool) -> Result<StartupChange, AppError> {
            let mut system = self.system.borrow_mut();
            let entry = system
                .startup
                .iter_mut()
                .find(|entry| entry.id == id)
                .ok_or_else(|| AppError::runtime(format!("startup entry not found: {id}")))?;
            if entry.enabled == enabled {
                return Ok(StartupChange {
                    id: id.to_string(),
                    enabled,
                    changed: false,
                });
            }
            entry.enabled = enabled;
            Ok(StartupChange {
                id: id.to_string(),
                enabled,
                changed: true,
            })
        }

        fn kill_process(&self, pid: u32) -> Result<ProcessInfo, AppError> {
            let mut system = self.system.borrow_mut();
            let index = system
                .processes
                .iter()
                .position(|process| process.pid == pid)
                .ok_or_else(|| AppError::runtime(format!("process not found: {pid}")))?;
            Ok(system.processes.remove(index))
        }

        fn trim_processes(&self, _candidates: &[ProcessInfo]) -> Result<TrimCounts, AppError> {
            Ok(self.trim)
        }
    }

    fn full_system() -> SystemInfo {
        SystemInfo {
            memory: MemoryInfo {
                total_bytes: 17179869184,
                used_bytes: 8589934592,
            },
            disks: vec![DiskInfo {
                mount: "C:\\".into(),
                total_bytes: 536870912000,
                free_bytes: 107374182400,
            }],
            processes: vec![
                ProcessInfo {
                    pid: 1200,
                    name: "chrome.exe".into(),
                    memory_bytes: 524288000,
                },
                ProcessInfo {
                    pid: 800,
                    name: "explorer.exe".into(),
                    memory_bytes: 209715200,
                },
                ProcessInfo {
                    pid: 400,
                    name: "lsass.exe".into(),
                    memory_bytes: 104857600,
                },
                ProcessInfo {
                    pid: 1500,
                    name: "code.exe".into(),
                    memory_bytes: 209715200,
                },
            ],
            startup: vec![
                StartupInfo {
                    id: "spotify".into(),
                    name: "Spotify".into(),
                    command: "C:\\Program Files\\Spotify\\Spotify.exe".into(),
                    scope: StartupScope::HkcuRun,
                    enabled: true,
                },
                StartupInfo {
                    id: "discord".into(),
                    name: "Discord".into(),
                    command: "C:\\Users\\User\\AppData\\Local\\Discord\\Update.exe --processStart Discord.exe".into(),
                    scope: StartupScope::HkcuRun,
                    enabled: false,
                },
                StartupInfo {
                    id: "onedrive".into(),
                    name: "Microsoft OneDrive".into(),
                    command: "C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe /background".into(),
                    scope: StartupScope::HklmRun,
                    enabled: true,
                },
            ],
        }
    }

    fn empty_system() -> SystemInfo {
        SystemInfo {
            memory: MemoryInfo {
                total_bytes: 0,
                used_bytes: 0,
            },
            disks: vec![],
            processes: vec![],
            startup: vec![],
        }
    }

    fn write_file(path: &std::path::Path, bytes: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut file = fs::File::create(path).unwrap();
        file.write_all(&vec![b'x'; bytes]).unwrap();
    }

    fn junk_backend(root: &std::path::Path, system: SystemInfo) -> FakeBackend {
        let mut backend = FakeBackend::new(system);
        backend.junk = vec![
            (
                JunkCategory::UserTemp,
                root.join("Users/User/AppData/Local/Temp"),
            ),
            (JunkCategory::SystemTemp, root.join("Windows/Temp")),
            (JunkCategory::RecycleBin, root.join("$Recycle.Bin")),
            (
                JunkCategory::ChromeCache,
                root.join("Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache"),
            ),
            (
                JunkCategory::EdgeCache,
                root.join("Users/User/AppData/Local/Microsoft/Edge/User Data/Default/Cache"),
            ),
        ];
        backend
    }

    /// Build the five-file junk tree used by the text expectations (7780 bytes).
    fn full_junk_tree(root: &std::path::Path) {
        write_file(&root.join("Users/User/AppData/Local/Temp/a.tmp"), 2048);
        write_file(&root.join("Users/User/AppData/Local/Temp/sub/b.tmp"), 1024);
        write_file(&root.join("Windows/Temp/old.log"), 512);
        write_file(&root.join("$Recycle.Bin/$RABC123.txt"), 100);
        write_file(
            &root.join("Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache/cache.bin"),
            4096,
        );
    }

    #[test]
    fn scan_text_full_and_empty() {
        let temp = TempDir::new("cmd-scan");
        full_junk_tree(temp.path());
        let backend = junk_backend(temp.path(), full_system());
        let outcome = execute(&backend, &Command::Scan, false).unwrap();
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(
            outcome.stdout,
            "PC Health Report\n\
             Memory: 8.0 GiB used of 16.0 GiB (50%)\n\
             Disks:\n\
             \x20 C:\\: 100.0 GiB free of 500.0 GiB (20% free)\n\
             Junk files: 5 files, 7.6 KiB\n\
             Startup entries: 3 (2 enabled, 1 disabled)\n\
             Top processes (top 3 of 4):\n\
             \x20 chrome.exe (1200) 500.0 MiB\n\
             \x20 explorer.exe (800) 200.0 MiB\n\
             \x20 code.exe (1500) 200.0 MiB\n"
        );

        let empty = FakeBackend::new(empty_system());
        let outcome = execute(&empty, &Command::Scan, false).unwrap();
        assert_eq!(
            outcome.stdout,
            "PC Health Report\n\
             Memory: 0 B used of 0 B (0%)\n\
             Disks: none\n\
             Junk files: 0 files, 0 B\n\
             Startup entries: 0 (0 enabled, 0 disabled)\n\
             Top processes: none\n"
        );
    }

    #[test]
    fn scan_text_shows_all_processes_when_three_or_fewer() {
        let mut system = full_system();
        system.processes.truncate(3);
        let backend = FakeBackend::new(system);
        let outcome = execute(&backend, &Command::Scan, false).unwrap();
        assert!(outcome.stdout.contains("Top processes (3):\n"));
        assert!(!outcome.stdout.contains("top 3 of"));
    }

    #[test]
    fn scan_json_has_the_pinned_shape() {
        let temp = TempDir::new("cmd-scan-json");
        full_junk_tree(temp.path());
        let backend = junk_backend(temp.path(), full_system());
        let outcome = execute(&backend, &Command::Scan, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["memory"]["total_bytes"], 17179869184u64);
        assert_eq!(value["memory"]["used_bytes"], 8589934592u64);
        assert_eq!(value["memory"]["used_percent"], 50);
        assert_eq!(value["disks"][0]["mount"], "C:\\");
        assert_eq!(value["disks"][0]["total_bytes"], 536870912000u64);
        assert_eq!(value["disks"][0]["free_bytes"], 107374182400u64);
        assert_eq!(value["disks"][0]["free_percent"], 20);
        assert_eq!(value["junk"]["files"], 5);
        assert_eq!(value["junk"]["bytes"], 7780);
        assert_eq!(value["startup"]["total"], 3);
        assert_eq!(value["startup"]["enabled"], 2);
        assert_eq!(value["startup"]["disabled"], 1);
        let top = value["top_processes"].as_array().unwrap();
        assert_eq!(top.len(), 3);
        assert_eq!(top[0]["pid"], 1200);
        assert_eq!(top[0]["name"], "chrome.exe");
        assert_eq!(top[0]["memory_bytes"], 524288000u64);
        assert_eq!(top[1]["pid"], 800);
        assert_eq!(top[2]["pid"], 1500);
        // Key order: memory, disks, junk, startup, top_processes (serialized from structs).
        assert_key_order(
            &outcome.stdout,
            &["memory", "disks", "junk", "startup", "top_processes"],
        );
        assert!(outcome.stdout.ends_with("}\n"));
    }

    #[test]
    fn clean_dry_run_lists_without_deleting() {
        let temp = TempDir::new("cmd-clean-dry");
        full_junk_tree(temp.path());
        let backend = junk_backend(temp.path(), full_system());
        let prefix = crate::format::display_path(temp.path());

        let outcome = execute(&backend, &Command::Clean { apply: false }, false).unwrap();
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(
            outcome.stdout,
            format!(
                "Dry run: 5 junk files, 7.6 KiB. Pass --apply to delete.\n\
                 \x20 user-temp: {p}/Users/User/AppData/Local/Temp/a.tmp (2.0 KiB)\n\
                 \x20 user-temp: {p}/Users/User/AppData/Local/Temp/sub/b.tmp (1.0 KiB)\n\
                 \x20 system-temp: {p}/Windows/Temp/old.log (512 B)\n\
                 \x20 recycle-bin: {p}/$Recycle.Bin/$RABC123.txt (100 B)\n\
                 \x20 chrome-cache: {p}/Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache/cache.bin (4.0 KiB)\n",
                p = prefix
            )
        );
        assert!(
            temp.path()
                .join("Users/User/AppData/Local/Temp/a.tmp")
                .exists()
        );

        let outcome = execute(&backend, &Command::Clean { apply: false }, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["dry_run"], true);
        assert_eq!(value["total_files"], 5);
        assert_eq!(value["total_bytes"], 7780);
        assert_eq!(value["deleted_files"], 0);
        assert_eq!(value["deleted_bytes"], 0);
        let files = value["files"].as_array().unwrap();
        assert_eq!(files.len(), 5);
        assert_eq!(files[0]["category"], "user-temp");
        assert_eq!(files[0]["bytes"], 2048);
        assert_eq!(files[0]["deleted"], false);
        assert!(files[0].get("error").is_none());
        assert_eq!(value["files"][4]["category"], "chrome-cache");
    }

    #[test]
    fn clean_apply_deletes_and_reports() {
        let temp = TempDir::new("cmd-clean-apply");
        full_junk_tree(temp.path());
        let backend = junk_backend(temp.path(), full_system());
        let prefix = crate::format::display_path(temp.path());

        let outcome = execute(&backend, &Command::Clean { apply: true }, false).unwrap();
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(
            outcome.stdout,
            format!(
                "Deleted 5 junk files, 7.6 KiB.\n\
                 \x20 user-temp: {p}/Users/User/AppData/Local/Temp/a.tmp (2.0 KiB)\n\
                 \x20 user-temp: {p}/Users/User/AppData/Local/Temp/sub/b.tmp (1.0 KiB)\n\
                 \x20 system-temp: {p}/Windows/Temp/old.log (512 B)\n\
                 \x20 recycle-bin: {p}/$Recycle.Bin/$RABC123.txt (100 B)\n\
                 \x20 chrome-cache: {p}/Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache/cache.bin (4.0 KiB)\n",
                p = prefix
            )
        );
        assert!(
            !temp
                .path()
                .join("Users/User/AppData/Local/Temp/a.tmp")
                .exists()
        );
        assert!(!temp.path().join("Windows/Temp/old.log").exists());
        assert!(
            temp.path()
                .join("Users/User/AppData/Local/Temp/sub")
                .is_dir()
        );

        // A second apply finds nothing left, in text and JSON.
        let outcome = execute(&backend, &Command::Clean { apply: true }, false).unwrap();
        assert_eq!(outcome.stdout, "No junk files found.\n");
        assert_eq!(outcome.exit_code, 0);
        let outcome = execute(&backend, &Command::Clean { apply: true }, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["dry_run"], false);
        assert_eq!(value["files"], serde_json::json!([]));
        assert_eq!(value["deleted_files"], 0);
    }

    #[test]
    fn clean_apply_json_reports_deleted_counts() {
        let temp = TempDir::new("cmd-clean-json");
        full_junk_tree(temp.path());
        let backend = junk_backend(temp.path(), full_system());
        let outcome = execute(&backend, &Command::Clean { apply: true }, true).unwrap();
        assert_eq!(outcome.exit_code, 0);
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["dry_run"], false);
        assert_eq!(value["total_files"], 5);
        assert_eq!(value["total_bytes"], 7780);
        assert_eq!(value["deleted_files"], 5);
        assert_eq!(value["deleted_bytes"], 7780);
        for file in value["files"].as_array().unwrap() {
            assert_eq!(file["deleted"], true);
            assert!(file.get("error").is_none());
        }
    }

    #[test]
    fn clean_apply_partial_failure_keeps_going_and_exits_one() {
        let temp = TempDir::new("cmd-clean-fail");
        full_junk_tree(temp.path());
        let backend = junk_backend(temp.path(), full_system());
        let prefix = crate::format::display_path(temp.path());

        let mut attempts = 0;
        let outcome = clean_with(&backend, true, false, |file| {
            attempts += 1;
            if file.display.ends_with("old.log") {
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            } else {
                fs::remove_file(&file.path)
            }
        })
        .unwrap();
        assert_eq!(attempts, 5);
        assert_eq!(outcome.exit_code, 1);
        assert_eq!(
            outcome.stdout,
            format!(
                "Deleted 4 junk files, 7.1 KiB.\n\
                 \x20 user-temp: {p}/Users/User/AppData/Local/Temp/a.tmp (2.0 KiB)\n\
                 \x20 user-temp: {p}/Users/User/AppData/Local/Temp/sub/b.tmp (1.0 KiB)\n\
                 \x20 recycle-bin: {p}/$Recycle.Bin/$RABC123.txt (100 B)\n\
                 \x20 chrome-cache: {p}/Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache/cache.bin (4.0 KiB)\n\
                 Skipped 1 junk file:\n\
                 \x20 system-temp: {p}/Windows/Temp/old.log (permission denied)\n",
                p = prefix
            )
        );

        // JSON variant: the failed file carries deleted=false plus the error string.
        // Fresh tree, because the text run above already removed the files it could.
        let json_temp = TempDir::new("cmd-clean-fail-json");
        full_junk_tree(json_temp.path());
        let json_backend = junk_backend(json_temp.path(), full_system());
        let mut attempts = 0;
        let outcome = clean_with(&json_backend, true, true, |file| {
            attempts += 1;
            if file.display.ends_with("old.log") {
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            } else {
                Err(io::Error::from_raw_os_error(32))
            }
        })
        .unwrap();
        assert_eq!(attempts, 5);
        assert_eq!(outcome.exit_code, 1);
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["deleted_files"], 0);
        assert_eq!(value["deleted_bytes"], 0);
        let files = value["files"].as_array().unwrap();
        assert_eq!(files[0]["deleted"], false);
        assert_eq!(files[0]["error"], "file is in use");
        assert_eq!(files[2]["error"], "permission denied");
    }

    #[test]
    fn clean_empty_says_no_junk_files() {
        let backend = FakeBackend::new(empty_system());
        for apply in [false, true] {
            let outcome = execute(&backend, &Command::Clean { apply }, false).unwrap();
            assert_eq!(outcome.stdout, "No junk files found.\n");
            assert_eq!(outcome.exit_code, 0);
        }
    }

    #[test]
    fn startup_list_sorts_by_id_in_text_and_json() {
        let backend = FakeBackend::new(full_system());
        let outcome = execute(&backend, &Command::StartupList, false).unwrap();
        assert_eq!(
            outcome.stdout,
            "Startup entries (3):\n\
             \x20 discord: disabled | Discord | C:\\Users\\User\\AppData\\Local\\Discord\\Update.exe --processStart Discord.exe | hkcu-run\n\
             \x20 onedrive: enabled | Microsoft OneDrive | C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe /background | hklm-run\n\
             \x20 spotify: enabled | Spotify | C:\\Program Files\\Spotify\\Spotify.exe | hkcu-run\n"
        );

        let outcome = execute(&backend, &Command::StartupList, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["total"], 3);
        assert_eq!(value["enabled"], 2);
        assert_eq!(value["disabled"], 1);
        let entries = value["entries"].as_array().unwrap();
        let ids: Vec<&str> = entries.iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["discord", "onedrive", "spotify"]);
        assert_eq!(entries[0]["enabled"], false);
        assert_eq!(entries[0]["scope"], "hkcu-run");
        assert_key_order(
            &outcome.stdout,
            &["total", "enabled", "disabled", "entries"],
        );
    }

    #[test]
    fn startup_set_text_and_json_messages() {
        let backend = FakeBackend::new(full_system());
        let outcome = execute(
            &backend,
            &Command::StartupSet {
                enable: false,
                id: "spotify".into(),
            },
            false,
        )
        .unwrap();
        assert_eq!(outcome.stdout, "Disabled startup entry 'spotify'.\n");
        assert_eq!(outcome.exit_code, 0);

        let outcome = execute(
            &backend,
            &Command::StartupSet {
                enable: false,
                id: "discord".into(),
            },
            false,
        )
        .unwrap();
        assert_eq!(
            outcome.stdout,
            "Startup entry 'discord' is already disabled.\n"
        );

        let outcome = execute(
            &backend,
            &Command::StartupSet {
                enable: true,
                id: "discord".into(),
            },
            false,
        )
        .unwrap();
        assert_eq!(outcome.stdout, "Enabled startup entry 'discord'.\n");

        let outcome = execute(
            &backend,
            &Command::StartupSet {
                enable: true,
                id: "discord".into(),
            },
            true,
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"id": "discord", "enabled": true, "changed": false})
        );
        assert_key_order(&outcome.stdout, &["id", "enabled", "changed"]);

        let missing = execute(
            &backend,
            &Command::StartupSet {
                enable: false,
                id: "nope".into(),
            },
            false,
        )
        .unwrap_err();
        assert_eq!(missing.message(), "startup entry not found: nope");
        assert_eq!(missing.exit_code(), 1);
    }

    #[test]
    fn protected_processes_are_matched_case_insensitively() {
        for name in [
            "System",
            "SYSTEM",
            "system idle process",
            "Registry",
            "Memory Compression",
            "Secure System",
            "smss.exe",
            "CSRSS.EXE",
            "wininit.exe",
            "Services.exe",
            "LSASS.EXE",
            "WinLogon.exe",
        ] {
            assert!(is_protected_process(name), "{name} should be protected");
        }
        for name in [
            "chrome.exe",
            "code.exe",
            "explorer.exe",
            "system32.exe",
            "lsass",
        ] {
            assert!(
                !is_protected_process(name),
                "{name} should not be protected"
            );
        }
    }

    #[test]
    fn boost_dry_run_text_skips_protected_and_lists_candidates() {
        let mut system = full_system();
        system.processes.push(ProcessInfo {
            pid: 4,
            name: "System".into(),
            memory_bytes: 999_000_000,
        });
        let backend = FakeBackend::new(system);
        let outcome = execute(&backend, &Command::Boost { apply: false }, false).unwrap();
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(
            outcome.stdout,
            "Dry run: 3 processes can have working sets trimmed (up to 900.0 MiB). Pass --apply to trim.\n\
             \x20 chrome.exe (1200) 500.0 MiB\n\
             \x20 explorer.exe (800) 200.0 MiB\n\
             \x20 code.exe (1500) 200.0 MiB\n"
        );
    }

    #[test]
    fn boost_apply_text_json_and_skipped_line() {
        let mut backend = FakeBackend::new(full_system());
        backend.trim = TrimCounts {
            trimmed: 3,
            skipped: 0,
        };
        let outcome = execute(&backend, &Command::Boost { apply: true }, false).unwrap();
        assert_eq!(
            outcome.stdout,
            "Trimmed 3 processes (working sets up to 900.0 MiB).\n\
             \x20 chrome.exe (1200) 500.0 MiB\n\
             \x20 explorer.exe (800) 200.0 MiB\n\
             \x20 code.exe (1500) 200.0 MiB\n"
        );

        let outcome = execute(&backend, &Command::Boost { apply: true }, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["dry_run"], false);
        assert_eq!(value["candidate_count"], 3);
        assert_eq!(value["candidate_bytes"], 943718400u64);
        assert_eq!(value["trimmed"], 3);
        assert_eq!(value["skipped"], 0);
        assert_key_order(
            &outcome.stdout,
            &[
                "dry_run",
                "candidate_count",
                "candidate_bytes",
                "trimmed",
                "skipped",
                "processes",
            ],
        );

        let mut skipped_backend = FakeBackend::new(full_system());
        skipped_backend.trim = TrimCounts {
            trimmed: 2,
            skipped: 1,
        };
        let outcome = execute(&skipped_backend, &Command::Boost { apply: true }, false).unwrap();
        assert_eq!(
            outcome.stdout,
            "Trimmed 2 processes (working sets up to 900.0 MiB).\n\
             Skipped 1 processes.\n\
             \x20 chrome.exe (1200) 500.0 MiB\n\
             \x20 explorer.exe (800) 200.0 MiB\n\
             \x20 code.exe (1500) 200.0 MiB\n"
        );
    }

    #[test]
    fn boost_excludes_own_process_only_when_live() {
        let mut system = full_system();
        system.processes.push(ProcessInfo {
            pid: 4242,
            name: "voltcare.exe".into(),
            memory_bytes: 1000,
        });

        let fixture_like = FakeBackend::new(system.clone());
        let outcome = execute(&fixture_like, &Command::Boost { apply: false }, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["candidate_count"], 4);

        let mut live_like = FakeBackend::new(system);
        live_like.self_pid = Some(4242);
        let outcome = execute(&live_like, &Command::Boost { apply: false }, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["candidate_count"], 3);
        assert!(
            value["processes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["pid"] != 4242)
        );
    }

    #[test]
    fn processes_list_text_json_and_top() {
        let backend = FakeBackend::new(full_system());
        let outcome = execute(&backend, &Command::ProcessesList { top: None }, false).unwrap();
        assert_eq!(
            outcome.stdout,
            "Processes (4):\n\
             \x20 chrome.exe (1200) 500.0 MiB\n\
             \x20 explorer.exe (800) 200.0 MiB\n\
             \x20 code.exe (1500) 200.0 MiB\n\
             \x20 lsass.exe (400) 100.0 MiB\n"
        );

        let outcome = execute(&backend, &Command::ProcessesList { top: Some(2) }, false).unwrap();
        assert_eq!(
            outcome.stdout,
            "Processes (top 2 of 4):\n\
             \x20 chrome.exe (1200) 500.0 MiB\n\
             \x20 explorer.exe (800) 200.0 MiB\n"
        );

        // --top beyond the total still uses the (top N of N) header.
        let outcome = execute(&backend, &Command::ProcessesList { top: Some(10) }, false).unwrap();
        assert!(outcome.stdout.starts_with("Processes (top 4 of 4):\n"));
        assert_eq!(outcome.stdout.lines().count(), 5);

        let outcome = execute(&backend, &Command::ProcessesList { top: Some(2) }, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(value["total"], 4);
        assert_eq!(value["processes"].as_array().unwrap().len(), 2);
        assert_key_order(&outcome.stdout, &["total", "processes"]);
    }

    #[test]
    fn processes_kill_text_json_and_missing() {
        let backend = FakeBackend::new(full_system());
        let outcome = execute(&backend, &Command::ProcessesKill { pid: 1500 }, false).unwrap();
        assert_eq!(outcome.stdout, "Killed process code.exe (1500).\n");
        assert_eq!(backend.system().unwrap().processes.len(), 3);

        let outcome = execute(&backend, &Command::ProcessesKill { pid: 1200 }, true).unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"pid": 1200, "name": "chrome.exe", "killed": true})
        );

        let err = execute(&backend, &Command::ProcessesKill { pid: 9999 }, false).unwrap_err();
        assert_eq!(err.message(), "process not found: 9999");
    }

    #[test]
    fn disk_text_json_and_errors() {
        let temp = TempDir::new("cmd-disk");
        full_junk_tree(temp.path());
        write_file(&temp.path().join("system.json"), 1196);
        let prefix = crate::format::display_path(temp.path());
        let backend = FakeBackend::new(empty_system());

        let outcome = execute(
            &backend,
            &Command::Disk {
                path: Some(prefix.clone()),
            },
            false,
        )
        .unwrap();
        assert_eq!(
            outcome.stdout,
            format!(
                "Disk usage for {p} (6 files, 8.8 KiB):\n\
                 \x20 Users  7.0 KiB\n\
                 \x20 system.json  1.2 KiB\n\
                 \x20 Windows  512 B\n\
                 \x20 $Recycle.Bin  100 B\n",
                p = prefix
            )
        );

        // `Windows` has one immediate child, the directory `Temp` (old.log is one level deeper).
        let sub = format!("{prefix}/Windows");
        let outcome = execute(
            &backend,
            &Command::Disk {
                path: Some(sub.clone()),
            },
            true,
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "path": sub,
                "total_files": 1,
                "total_bytes": 512,
                "entries": [{"name": "Temp", "bytes": 512, "is_dir": true}]
            })
        );
        assert_key_order(
            &outcome.stdout,
            &["path", "total_files", "total_bytes", "entries"],
        );
        assert_key_order(&outcome.stdout, &["name", "bytes", "is_dir"]);

        // One level deeper, `Windows/Temp` lists the file inside it.
        let leaf = format!("{prefix}/Windows/Temp");
        let outcome = execute(
            &backend,
            &Command::Disk {
                path: Some(leaf.clone()),
            },
            true,
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&outcome.stdout).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "path": leaf,
                "total_files": 1,
                "total_bytes": 512,
                "entries": [{"name": "old.log", "bytes": 512, "is_dir": false}]
            })
        );

        let missing = execute(
            &backend,
            &Command::Disk {
                path: Some(format!("{prefix}/nope")),
            },
            false,
        )
        .unwrap_err();
        assert_eq!(missing.message(), format!("path not found: {prefix}/nope"));
        assert_eq!(missing.exit_code(), 1);

        let file = execute(
            &backend,
            &Command::Disk {
                path: Some(format!("{prefix}/system.json")),
            },
            false,
        )
        .unwrap_err();
        assert_eq!(
            file.message(),
            format!("not a directory: {prefix}/system.json")
        );
    }

    #[test]
    fn disk_defaults_to_backend_directory_and_normalizes_display() {
        let temp = TempDir::new("cmd-disk-default");
        write_file(&temp.path().join("only.bin"), 10);
        let mut backend = FakeBackend::new(empty_system());
        backend.disk_dir = (
            temp.path().to_path_buf(),
            crate::format::display_path(temp.path()),
        );
        let outcome = execute(&backend, &Command::Disk { path: None }, false).unwrap();
        assert!(outcome.stdout.starts_with("Disk usage for "));
        assert!(
            outcome
                .stdout
                .contains("(1 file, 10 B):\n  only.bin  10 B\n")
        );
    }

    #[test]
    fn help_outcome_is_the_help_constant() {
        let backend = FakeBackend::new(empty_system());
        let outcome = execute(&backend, &Command::Help, false).unwrap();
        assert_eq!(outcome.stdout, crate::cli::HELP);
        assert_eq!(outcome.exit_code, 0);
    }
}
