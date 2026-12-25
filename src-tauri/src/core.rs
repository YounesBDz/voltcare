// VoltCare — 100% Offline Windows PC Health, Junk Cleaner, Startup, RAM Boost & Disk Manager
// Author: YounesBDz (https://github.com/YounesBDz)
// Repository: https://github.com/YounesBDz/voltcare
// License: MIT

use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::{Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
};
use winreg::enums::*;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
const DISABLED_REG_PREFIX: &str = "voltcare-disabled:";
const DISABLED_FILE_SUFFIX: &str = ".voltcare-disabled";
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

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
    "voltcare.exe",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveInfo {
    pub mount: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub used_pct: u32,
    pub total_fmt: String,
    pub free_fmt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub memory_fmt: String,
    pub cpu_pct: f32,
    pub protected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSnapshot {
    pub timestamp: String,
    pub is_admin: bool,
    pub computer_name: String,
    pub os_name: String,
    pub cpu_name: String,
    pub cpu_cores: usize,
    pub cpu_usage_pct: f32,
    pub ram_total_bytes: u64,
    pub ram_used_bytes: u64,
    pub ram_free_bytes: u64,
    pub ram_pct: u32,
    pub ram_total_fmt: String,
    pub ram_used_fmt: String,
    pub ram_free_fmt: String,
    pub process_count: usize,
    pub drives: Vec<DriveInfo>,
    pub top_processes: Vec<ProcessEntry>,
    pub health_score: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JunkCategorySummary {
    pub id: String,
    pub label: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub total_fmt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JunkFileItem {
    pub category: String,
    pub path: String,
    pub bytes: u64,
    pub size_fmt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JunkScanReport {
    pub total_files: usize,
    pub total_bytes: u64,
    pub total_fmt: String,
    pub categories: Vec<JunkCategorySummary>,
    pub sample_files: Vec<JunkFileItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JunkCleanResult {
    pub deleted_files: usize,
    pub deleted_bytes: u64,
    pub deleted_fmt: String,
    pub skipped_files: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub scope: String,
    pub scope_label: String,
    pub enabled: bool,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoostResult {
    pub trimmed_count: usize,
    pub skipped_count: usize,
    pub ram_before_fmt: String,
    pub ram_after_fmt: String,
    pub reclaimed_bytes: u64,
    pub reclaimed_fmt: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskChildEntry {
    pub name: String,
    pub full_path: String,
    pub bytes: u64,
    pub size_fmt: String,
    pub pct: f32,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskAnalysisReport {
    pub path: String,
    pub parent_path: Option<String>,
    pub total_files: usize,
    pub total_bytes: u64,
    pub total_fmt: String,
    pub entries: Vec<DiskChildEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickPath {
    pub label: String,
    pub path: String,
}

pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MIB {
        format!("{:.1} KiB", b / KIB)
    } else if b < GIB {
        format!("{:.1} MiB", b / MIB)
    } else if b < TIB {
        format!("{:.2} GiB", b / GIB)
    } else {
        format!("{:.2} TiB", b / TIB)
    }
}

pub fn pct_u32(part: u64, total: u64) -> u32 {
    if total == 0 {
        return 0;
    }
    ((part as f64 / total as f64) * 100.0).round() as u32
}

pub fn is_protected_process(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    PROTECTED_PROCESSES.iter().any(|p| *p == lower)
}

pub fn is_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink() || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

pub fn run_hidden(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to launch {program}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub fn is_elevated() -> bool {
    Command::new("net.exe")
        .args(["session"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn collect_dashboard(sys: &mut System, is_admin: bool) -> DashboardSnapshot {
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory().with_cpu(),
    );

    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "Windows Processor".into());
    let cpu_cores = sys.cpus().len();
    let cpu_usage_pct = sys.global_cpu_usage();

    let ram_total = sys.total_memory();
    let ram_used = sys.used_memory();
    let ram_free = ram_total.saturating_sub(ram_used);
    let ram_pct = pct_u32(ram_used, ram_total);

    let mut drives: Vec<DriveInfo> = Disks::new_with_refreshed_list()
        .map(|disks| {
            disks
                .iter()
                .map(|d| {
                    let total = d.total_space();
                    let free = d.available_space();
                    let used = total.saturating_sub(free);
                    DriveInfo {
                        mount: d.mount_point().to_string_lossy().to_string(),
                        total_bytes: total,
                        free_bytes: free,
                        used_bytes: used,
                        used_pct: pct_u32(used, total),
                        total_fmt: format_bytes(total),
                        free_fmt: format_bytes(free),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    drives.sort_by(|a, b| a.mount.cmp(&b.mount));

    let own_pid = std::process::id();
    let mut procs: Vec<ProcessEntry> = sys
        .processes()
        .iter()
        .map(|(pid, proc_info)| {
            let pid_u32 = pid.as_u32();
            let name = proc_info.name().to_string_lossy().to_string();
            let mem = proc_info.memory();
            ProcessEntry {
                pid: pid_u32,
                protected: pid_u32 == own_pid || is_protected_process(&name),
                name,
                memory_bytes: mem,
                memory_fmt: format_bytes(mem),
                cpu_pct: proc_info.cpu_usage(),
            }
        })
        .collect();
    let process_count = procs.len();
    procs.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes).then(a.pid.cmp(&b.pid)));
    let top_processes = procs.into_iter().take(6).collect();

    // Calculate clean health score (0..=100)
    let mut score: i32 = 100;
    if ram_pct >= 85 {
        score -= 28;
    } else if ram_pct >= 70 {
        score -= 14;
    } else if ram_pct >= 55 {
        score -= 5;
    }
    if let Some(sys_drive) = drives.first() {
        if sys_drive.used_pct >= 90 {
            score -= 25;
        } else if sys_drive.used_pct >= 80 {
            score -= 12;
        }
    }
    if cpu_usage_pct >= 85.0 {
        score -= 15;
    } else if cpu_usage_pct >= 65.0 {
        score -= 6;
    }
    let health_score = score.clamp(10, 100) as u32;

    DashboardSnapshot {
        timestamp: Local::now().format("%H:%M:%S").to_string(),
        is_admin,
        computer_name: System::host_name().unwrap_or_else(|_| "Windows PC".into()),
        os_name: System::long_os_version().unwrap_or_else(|_| "Windows 10/11".into()),
        cpu_name,
        cpu_cores,
        cpu_usage_pct,
        ram_total_bytes: ram_total,
        ram_used_bytes: ram_used,
        ram_free_bytes: ram_free,
        ram_pct,
        ram_total_fmt: format_bytes(ram_total),
        ram_used_fmt: format_bytes(ram_used),
        ram_free_fmt: format_bytes(ram_free),
        process_count,
        drives,
        top_processes,
        health_score,
    }
}

fn junk_roots() -> Vec<(&'static str, &'static str, PathBuf)> {
    let mut out = Vec::new();
    let temp_dir = std::env::var_os("TEMP")
        .or_else(|| std::env::var_os("TMP"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    out.push(("user-temp", "User Temp", temp_dir));

    let sys_root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    out.push(("system-temp", "Windows Temp", sys_root.join("Temp")));

    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    out.push((
        "recycle-bin",
        "Recycle Bin",
        PathBuf::from(format!(r"{sys_drive}\$Recycle.Bin")),
    ));

    if let Some(local_app) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        out.push((
            "chrome-cache",
            "Chrome Cache",
            local_app
                .join("Google")
                .join("Chrome")
                .join("User Data")
                .join("Default")
                .join("Cache"),
        ));
        out.push((
            "edge-cache",
            "Edge Cache",
            local_app
                .join("Microsoft")
                .join("Edge")
                .join("User Data")
                .join("Default")
                .join("Cache"),
        ));
    }
    out
}

fn walk_regular_files(root: &Path, out: &mut Vec<(PathBuf, u64)>) {
    let Ok(meta) = fs::symlink_metadata(root) else {
        return;
    };
    if is_reparse_or_symlink(&meta) || !meta.is_dir() {
        return;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(m) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_or_symlink(&m) {
                continue;
            }
            if m.is_dir() {
                stack.push(path);
            } else if m.is_file() {
                out.push((path, m.len()));
            }
        }
    }
}

pub fn scan_junk() -> JunkScanReport {
    let mut categories = Vec::new();
    let mut all_items: Vec<JunkFileItem> = Vec::new();
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;

    for (id, label, root) in junk_roots() {
        let mut found = Vec::new();
        walk_regular_files(&root, &mut found);
        let cat_count = found.len();
        let cat_bytes: u64 = found.iter().map(|(_, s)| *s).sum();
        total_files += cat_count;
        total_bytes += cat_bytes;

        categories.push(JunkCategorySummary {
            id: id.into(),
            label: label.into(),
            file_count: cat_count,
            total_bytes: cat_bytes,
            total_fmt: format_bytes(cat_bytes),
        });

        for (p, sz) in found {
            all_items.push(JunkFileItem {
                category: id.into(),
                path: p.to_string_lossy().replace('\\', "/"),
                bytes: sz,
                size_fmt: format_bytes(sz),
            });
        }
    }

    // Show largest 120 junk files in UI preview so huge temp folders stay snappy
    all_items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.path.cmp(&b.path)));
    all_items.truncate(120);

    JunkScanReport {
        total_files,
        total_bytes,
        total_fmt: format_bytes(total_bytes),
        categories,
        sample_files: all_items,
    }
}

pub fn clean_junk(selected_categories: Option<Vec<String>>) -> JunkCleanResult {
    let mut deleted_files = 0usize;
    let mut deleted_bytes = 0u64;
    let mut skipped_files = 0usize;

    for (id, _label, root) in junk_roots() {
        if let Some(ref allow) = selected_categories {
            if !allow.iter().any(|c| c == id) {
                continue;
            }
        }
        let mut found = Vec::new();
        walk_regular_files(&root, &mut found);
        for (path, size) in found {
            match fs::remove_file(&path) {
                Ok(()) => {
                    deleted_files += 1;
                    deleted_bytes += size;
                }
                Err(_) => {
                    skipped_files += 1;
                }
            }
        }
    }

    let deleted_fmt = format_bytes(deleted_bytes);
    let message = if deleted_files == 0 && skipped_files == 0 {
        "No junk files to delete — system is already clean.".into()
    } else if skipped_files == 0 {
        format!("Cleaned {deleted_files} junk file(s) and freed {deleted_fmt}.")
    } else {
        format!(
            "Cleaned {deleted_files} junk file(s) ({deleted_fmt} freed). {skipped_files} active/in-use file(s) were safely skipped."
        )
    };

    JunkCleanResult {
        deleted_files,
        deleted_bytes,
        deleted_fmt,
        skipped_files,
        message,
    }
}

fn split_reg_disabled(name: &str) -> Option<&str> {
    name.strip_prefix(DISABLED_REG_PREFIX)
        .filter(|s| !s.is_empty())
}

fn split_file_disabled(name: &str) -> Option<&str> {
    name.strip_suffix(DISABLED_FILE_SUFFIX)
        .filter(|s| !s.is_empty())
}

fn user_startup_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| {
        PathBuf::from(p)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup")
    })
}

fn common_startup_folder() -> Option<PathBuf> {
    std::env::var_os("ProgramData").map(|p| {
        PathBuf::from(p)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup")
    })
}

fn collect_registry_startup(
    root: winreg::HKEY,
    scope: &str,
    scope_label: &str,
    requires_admin: bool,
    out: &mut Vec<StartupEntry>,
) {
    let Ok(key) = RegKey::predef(root).open_subkey_with_flags(RUN_KEY_PATH, KEY_READ) else {
        return;
    };
    for item in key.enum_values().flatten() {
        let (raw_name, raw_val) = item;
        if raw_name.is_empty() {
            continue;
        }
        let command = raw_val.to_string();
        let (name, enabled) = match split_reg_disabled(&raw_name) {
            Some(orig) => (orig.to_string(), false),
            None => (raw_name, true),
        };
        out.push(StartupEntry {
            id: format!("{scope}:{name}"),
            name,
            command,
            scope: scope.into(),
            scope_label: scope_label.into(),
            enabled,
            requires_admin,
        });
    }
}

fn collect_folder_startup(
    dir: &Path,
    scope: &str,
    scope_label: &str,
    requires_admin: bool,
    out: &mut Vec<StartupEntry>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname.eq_ignore_ascii_case("desktop.ini") || fname == DISABLED_FILE_SUFFIX {
            continue;
        }
        let (name, enabled) = match split_file_disabled(&fname) {
            Some(orig) => (orig.to_string(), false),
            None => (fname, true),
        };
        out.push(StartupEntry {
            id: format!("{scope}:{name}"),
            name,
            command: entry.path().to_string_lossy().to_string(),
            scope: scope.into(),
            scope_label: scope_label.into(),
            enabled,
            requires_admin,
        });
    }
}

pub fn list_startup_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    collect_registry_startup(
        HKEY_CURRENT_USER,
        "hkcu-run",
        "User Registry",
        false,
        &mut entries,
    );
    collect_registry_startup(
        HKEY_LOCAL_MACHINE,
        "hklm-run",
        "System Registry",
        true,
        &mut entries,
    );
    if let Some(dir) = user_startup_folder() {
        collect_folder_startup(&dir, "user-startup", "User Folder", false, &mut entries);
    }
    if let Some(dir) = common_startup_folder() {
        collect_folder_startup(
            &dir,
            "common-startup",
            "All Users Folder",
            true,
            &mut entries,
        );
    }
    entries.sort_by_key(|a| a.id.to_ascii_lowercase());
    entries
}

pub fn toggle_startup_entry(id: &str, enable: bool) -> Result<String, String> {
    let Some((scope, name)) = id.split_once(':') else {
        return Err(format!("Invalid startup entry id: {id}"));
    };
    match scope {
        "hkcu-run" | "hklm-run" => {
            let root = if scope == "hkcu-run" {
                HKEY_CURRENT_USER
            } else {
                HKEY_LOCAL_MACHINE
            };
            let key = RegKey::predef(root)
                .open_subkey_with_flags(RUN_KEY_PATH, KEY_READ | KEY_SET_VALUE)
                .map_err(|e| {
                    format!(
                        "Cannot open {scope} registry key (Administrator mode may be required): {e}"
                    )
                })?;
            let disabled_name = format!("{DISABLED_REG_PREFIX}{name}");
            let (from, to) = if enable {
                (disabled_name.as_str(), name)
            } else {
                (name, disabled_name.as_str())
            };
            let val = key.get_raw_value(from).map_err(|_| {
                format!("Startup entry '{name}' is already in that state or not found.")
            })?;
            key.set_raw_value(to, &val)
                .map_err(|e| format!("Failed to write startup entry: {e}"))?;
            key.delete_value(from)
                .map_err(|e| format!("Failed to clean old startup value: {e}"))?;
            Ok(format!(
                "{} startup entry '{name}'.",
                if enable { "Enabled" } else { "Disabled" }
            ))
        }
        "user-startup" | "common-startup" => {
            let dir = if scope == "user-startup" {
                user_startup_folder()
            } else {
                common_startup_folder()
            }
            .ok_or_else(|| "Startup folder path unavailable.".to_string())?;
            let disabled_name = format!("{name}{DISABLED_FILE_SUFFIX}");
            let (from, to) = if enable {
                (dir.join(&disabled_name), dir.join(name))
            } else {
                (dir.join(name), dir.join(&disabled_name))
            };
            if !from.exists() {
                return Err(format!(
                    "Startup file '{name}' is already in that state or missing."
                ));
            }
            fs::rename(&from, &to).map_err(|e| {
                format!("Failed to rename startup item (Admin may be required): {e}")
            })?;
            Ok(format!(
                "{} startup item '{name}'.",
                if enable { "Enabled" } else { "Disabled" }
            ))
        }
        _ => Err(format!("Unknown startup scope: {scope}")),
    }
}

pub fn list_processes(sys: &mut System) -> Vec<ProcessEntry> {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory().with_cpu(),
    );
    let own_pid = std::process::id();
    let mut procs: Vec<ProcessEntry> = sys
        .processes()
        .iter()
        .map(|(pid, p)| {
            let pid_u32 = pid.as_u32();
            let name = p.name().to_string_lossy().to_string();
            let mem = p.memory();
            ProcessEntry {
                pid: pid_u32,
                protected: pid_u32 == own_pid || is_protected_process(&name),
                name,
                memory_bytes: mem,
                memory_fmt: format_bytes(mem),
                cpu_pct: p.cpu_usage(),
            }
        })
        .collect();
    procs.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes).then(a.pid.cmp(&b.pid)));
    procs
}

pub fn kill_process(sys: &mut System, pid: u32) -> Result<String, String> {
    if pid == std::process::id() {
        return Err("Cannot terminate VoltCare itself.".into());
    }
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let target = sys
        .process(Pid::from_u32(pid))
        .ok_or_else(|| format!("Process PID {pid} not found."))?;
    let name = target.name().to_string_lossy().to_string();
    if is_protected_process(&name) {
        return Err(format!(
            "Refusing to terminate protected Windows process '{name}'."
        ));
    }
    if target.kill() {
        Ok(format!("Terminated {name} (PID {pid})."))
    } else {
        Err(format!(
            "Failed to terminate {name} (PID {pid}). Try running VoltCare as Administrator."
        ))
    }
}

pub fn apply_ram_boost(sys: &mut System) -> BoostResult {
    sys.refresh_memory();
    let ram_before = sys.used_memory();
    let procs = list_processes(sys);

    let mut trimmed_count = 0usize;
    let mut skipped_count = 0usize;

    for p in procs {
        if p.protected {
            continue;
        }
        // SAFETY: OpenProcess returns either a valid process handle or null. When non-null,
        // EmptyWorkingSet is called on that handle and CloseHandle always releases it immediately.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, p.pid);
            if handle.is_null() {
                skipped_count += 1;
                continue;
            }
            let ok = EmptyWorkingSet(handle) != 0;
            CloseHandle(handle);
            if ok {
                trimmed_count += 1;
            } else {
                skipped_count += 1;
            }
        }
    }

    sys.refresh_memory();
    let ram_after = sys.used_memory();
    let reclaimed = ram_before.saturating_sub(ram_after);

    BoostResult {
        trimmed_count,
        skipped_count,
        ram_before_fmt: format_bytes(ram_before),
        ram_after_fmt: format_bytes(ram_after),
        reclaimed_bytes: reclaimed,
        reclaimed_fmt: format_bytes(reclaimed),
        message: format!(
            "Trimmed {trimmed_count} process(es) — RAM {} -> {} (freed {}).",
            format_bytes(ram_before),
            format_bytes(ram_after),
            format_bytes(reclaimed)
        ),
    }
}

fn dir_recursive_stats(root: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    (files, bytes)
}

pub fn quick_disk_paths() -> Vec<QuickPath> {
    let mut list = Vec::new();
    if let Ok(disks) = Disks::new_with_refreshed_list() {
        for d in &disks {
            let m = d.mount_point().to_string_lossy().to_string();
            list.push(QuickPath {
                label: format!("Drive {m}"),
                path: m,
            });
        }
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let dl = home.join("Downloads");
        list.push(QuickPath {
            label: "User Profile".into(),
            path: home.to_string_lossy().to_string(),
        });
        if dl.exists() {
            list.push(QuickPath {
                label: "Downloads".into(),
                path: dl.to_string_lossy().to_string(),
            });
        }
    }
    let temp = std::env::var_os("TEMP")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    list.push(QuickPath {
        label: "Temp".into(),
        path: temp.to_string_lossy().to_string(),
    });
    list
}

pub fn analyze_disk(target_path: &str) -> Result<DiskAnalysisReport, String> {
    let path = PathBuf::from(target_path.trim());
    let meta = fs::symlink_metadata(&path)
        .map_err(|_| format!("Path not found or inaccessible: {target_path}"))?;
    if !meta.is_dir() {
        return Err(format!("Path is not a directory: {target_path}"));
    }

    let read =
        fs::read_dir(&path).map_err(|e| format!("Cannot read directory '{target_path}': {e}"))?;

    let mut raw: Vec<(String, String, u64, bool)> = Vec::new();
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;

    for entry in read.flatten() {
        let child_path = entry.path();
        let Ok(cmeta) = fs::symlink_metadata(&child_path) else {
            continue;
        };
        if is_reparse_or_symlink(&cmeta) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if cmeta.is_dir() {
            let (f, b) = dir_recursive_stats(&child_path);
            total_files += f;
            total_bytes += b;
            raw.push((name, child_path.to_string_lossy().to_string(), b, true));
        } else if cmeta.is_file() {
            let b = cmeta.len();
            total_files += 1;
            total_bytes += b;
            raw.push((name, child_path.to_string_lossy().to_string(), b, false));
        }
    }

    raw.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));

    let entries: Vec<DiskChildEntry> = raw
        .into_iter()
        .take(150)
        .map(|(name, full_path, bytes, is_dir)| {
            let pct = if total_bytes == 0 {
                0.0
            } else {
                ((bytes as f64 / total_bytes as f64) * 100.0) as f32
            };
            DiskChildEntry {
                name,
                full_path,
                bytes,
                size_fmt: format_bytes(bytes),
                pct,
                is_dir,
            }
        })
        .collect();

    let parent_path = path.parent().map(|p| p.to_string_lossy().to_string());

    Ok(DiskAnalysisReport {
        path: path.to_string_lossy().to_string(),
        parent_path,
        total_files,
        total_bytes,
        total_fmt: format_bytes(total_bytes),
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_uses_binary_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MiB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GiB");
    }

    #[test]
    fn protected_processes_are_case_insensitive() {
        assert!(is_protected_process("LSASS.EXE"));
        assert!(is_protected_process("Memory Compression"));
        assert!(is_protected_process("voltcare.exe"));
        assert!(!is_protected_process("chrome.exe"));
    }

    #[test]
    fn startup_disabled_markers_round_trip() {
        assert_eq!(
            split_reg_disabled("voltcare-disabled:Spotify"),
            Some("Spotify")
        );
        assert_eq!(split_reg_disabled("voltcare-disabled:"), None);
        assert_eq!(split_reg_disabled("Spotify"), None);
        assert_eq!(
            split_file_disabled("OneDrive.lnk.voltcare-disabled"),
            Some("OneDrive.lnk")
        );
        assert_eq!(split_file_disabled(".voltcare-disabled"), None);
    }

    #[test]
    fn disk_analysis_computes_recursive_sizes() {
        let dir = std::env::temp_dir().join(format!("voltcare-unit-disk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub").join("a.bin"), vec![0u8; 2048]).unwrap();
        fs::write(dir.join("root.txt"), vec![1u8; 512]).unwrap();

        let rep = analyze_disk(&dir.to_string_lossy()).unwrap();
        assert_eq!(rep.total_files, 2);
        assert_eq!(rep.total_bytes, 2560);
        assert_eq!(rep.entries[0].name, "sub");
        assert!(rep.entries[0].is_dir);
        assert_eq!(rep.entries[0].bytes, 2048);
        assert_eq!(rep.entries[1].name, "root.txt");
        assert!(!rep.entries[1].is_dir);

        let _ = fs::remove_dir_all(&dir);
    }
}
