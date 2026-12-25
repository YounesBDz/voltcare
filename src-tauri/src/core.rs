// VoltCare v3.0 — Core Telemetry, Junk Engine, Health Check, RAM Boost & Scheduler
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
use sysinfo::{Components, Disks, Networks, ProcessRefreshKind, ProcessesToUpdate, System};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
};
use winreg::enums::*;
use winreg::RegKey;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

pub const PROTECTED_PROCESSES: &[&str] = &[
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
    pub high_resource: bool,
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
    pub net_rx_kbs: f64,
    pub net_tx_kbs: f64,
    pub temp_c: Option<f32>,
    pub temp_source: String,
    pub process_count: usize,
    pub drives: Vec<DriveInfo>,
    pub top_processes: Vec<ProcessEntry>,
    pub health_score: u32,
    pub recommendations: Vec<String>,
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
pub struct CustomCleanupRule {
    pub id: String,
    pub label: String,
    pub path: String,
    pub extension_filter: String, // "*" or ".log,.tmp"
    pub enabled: bool,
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
pub struct HealthIssue {
    pub severity: String, // "OK" | "WARN" | "HIGH"
    pub area: String,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckReport {
    pub generated_at: String,
    pub score: u32,
    pub junk_files: usize,
    pub junk_fmt: String,
    pub startup_enabled: usize,
    pub pending_reboot: bool,
    pub windows_update_service: String,
    pub issues: Vec<HealthIssue>,
    pub report_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleStatus {
    pub enabled: bool,
    pub task_name: String,
    pub schedule: String,
    pub detail: String,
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

pub fn run_powershell(script: &str) -> Result<String, String> {
    run_hidden(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
    )
}

pub fn is_elevated() -> bool {
    Command::new("net.exe")
        .args(["session"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("VoltCare");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn read_system_temperature() -> (Option<f32>, String) {
    if let Ok(components) = Components::new_with_refreshed_list() {
        let mut best: Option<(f32, String)> = None;
        for c in &components {
            if let Some(t) = c.temperature() {
                if (10.0..=125.0).contains(&t) {
                    let lbl = c.label().to_string();
                    if best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
                        best = Some((t, lbl));
                    }
                }
            }
        }
        if let Some((t, lbl)) = best {
            return (Some(t), lbl);
        }
    }
    // Fallback to nvidia-smi GPU temp if available
    if let Ok(out) = run_hidden(
        "nvidia-smi.exe",
        &[
            "--query-gpu=temperature.gpu",
            "--format=csv,noheader,nounits",
        ],
    ) {
        if let Some(first) = out.lines().next() {
            if let Ok(val) = first.trim().parse::<f32>() {
                return (Some(val), "NVIDIA GPU".into());
            }
        }
    }
    (None, "Not exposed by hardware".into())
}

pub fn collect_dashboard(
    sys: &mut System,
    networks: &mut Networks,
    elapsed_secs: f64,
    is_admin: bool,
) -> DashboardSnapshot {
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory().with_cpu(),
    );
    networks.refresh(true);

    let mut rx_bytes: u64 = 0;
    let mut tx_bytes: u64 = 0;
    for data in networks.values() {
        rx_bytes = rx_bytes.saturating_add(data.received());
        tx_bytes = tx_bytes.saturating_add(data.transmitted());
    }
    let dt = elapsed_secs.max(0.2);
    let net_rx_kbs = (rx_bytes as f64 / 1024.0) / dt;
    let net_tx_kbs = (tx_bytes as f64 / 1024.0) / dt;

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
        .map(|(pid, p)| {
            let pid_u32 = pid.as_u32();
            let name = p.name().to_string_lossy().to_string();
            let mem = p.memory();
            let cpu = p.cpu_usage();
            ProcessEntry {
                pid: pid_u32,
                protected: pid_u32 == own_pid || is_protected_process(&name),
                high_resource: mem >= 350 * 1024 * 1024 || cpu >= 15.0,
                name,
                memory_bytes: mem,
                memory_fmt: format_bytes(mem),
                cpu_pct: cpu,
            }
        })
        .collect();
    let process_count = procs.len();
    procs.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes).then(a.pid.cmp(&b.pid)));
    let top_processes: Vec<ProcessEntry> = procs.into_iter().take(6).collect();

    let mut score: i32 = 100;
    let mut recs = Vec::new();
    if ram_pct >= 80 {
        score -= 24;
        recs.push(format!(
            "RAM usage is high ({ram_pct}%) — click Boost RAM to trim inactive working sets."
        ));
    } else if ram_pct >= 65 {
        score -= 10;
        recs.push(format!(
            "RAM usage is moderate ({ram_pct}%) — review top memory apps or run Boost RAM."
        ));
    }
    if let Some(sys_drive) = drives.first() {
        if sys_drive.used_pct >= 88 {
            score -= 22;
            recs.push(format!(
                "System drive {} is {}% full ({} free) — run Junk Cleaner or Large File Finder.",
                sys_drive.mount, sys_drive.used_pct, sys_drive.free_fmt
            ));
        } else if sys_drive.used_pct >= 78 {
            score -= 10;
            recs.push(format!(
                "System drive {} has {} free — check Downloads & Large Files to reclaim space.",
                sys_drive.mount, sys_drive.free_fmt
            ));
        }
    }
    if cpu_usage_pct >= 80.0 {
        score -= 14;
        recs.push("High CPU load detected — inspect active background processes.".into());
    }
    if recs.is_empty() {
        recs.push("System vitals look healthy. Run Health Check anytime for a full audit.".into());
    }

    let (temp_c, temp_source) = read_system_temperature();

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
        net_rx_kbs,
        net_tx_kbs,
        temp_c,
        temp_source,
        process_count,
        drives,
        top_processes,
        health_score: score.clamp(10, 100) as u32,
        recommendations: recs,
    }
}

pub fn load_custom_rules() -> Vec<CustomCleanupRule> {
    let path = app_data_dir().join("rules.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_custom_rules(rules: &[CustomCleanupRule]) -> Result<(), String> {
    let path = app_data_dir().join("rules.json");
    let json = serde_json::to_string_pretty(rules).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| format!("Failed to save custom rules: {e}"))
}

fn junk_roots() -> Vec<(String, String, PathBuf, String)> {
    let mut out = Vec::new();
    let temp_dir = std::env::var_os("TEMP")
        .or_else(|| std::env::var_os("TMP"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    out.push(("user-temp".into(), "User Temp".into(), temp_dir, "*".into()));

    let sys_root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    out.push((
        "system-temp".into(),
        "Windows Temp".into(),
        sys_root.join("Temp"),
        "*".into(),
    ));

    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    out.push((
        "recycle-bin".into(),
        "Recycle Bin".into(),
        PathBuf::from(format!(r"{sys_drive}\$Recycle.Bin")),
        "*".into(),
    ));

    if let Some(local_app) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        out.push((
            "chrome-cache".into(),
            "Chrome Cache".into(),
            local_app
                .join("Google")
                .join("Chrome")
                .join("User Data")
                .join("Default")
                .join("Cache"),
            "*".into(),
        ));
        out.push((
            "edge-cache".into(),
            "Edge Cache".into(),
            local_app
                .join("Microsoft")
                .join("Edge")
                .join("User Data")
                .join("Default")
                .join("Cache"),
            "*".into(),
        ));
        out.push((
            "brave-cache".into(),
            "Brave Cache".into(),
            local_app
                .join("BraveSoftware")
                .join("Brave-Browser")
                .join("User Data")
                .join("Default")
                .join("Cache"),
            "*".into(),
        ));
        out.push((
            "crash-dumps".into(),
            "App Crash Dumps".into(),
            local_app.join("CrashDumps"),
            "*".into(),
        ));
    }

    for rule in load_custom_rules() {
        if rule.enabled && !rule.path.trim().is_empty() {
            out.push((
                format!("custom:{}", rule.id),
                format!("Custom: {}", rule.label),
                PathBuf::from(rule.path.trim()),
                rule.extension_filter,
            ));
        }
    }
    out
}

fn matches_ext_filter(path: &Path, filter: &str) -> bool {
    let f = filter.trim();
    if f.is_empty() || f == "*" {
        return true;
    }
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let dot_ext = format!(".{}", ext.to_ascii_lowercase());
    f.split(',').any(|item| {
        let cleaned = item.trim().to_ascii_lowercase();
        cleaned == dot_ext || cleaned == ext.to_ascii_lowercase()
    })
}

pub fn walk_regular_files(root: &Path, ext_filter: &str, out: &mut Vec<(PathBuf, u64)>) {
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
            } else if m.is_file() && matches_ext_filter(&path, ext_filter) {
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

    for (id, label, root, ext_filter) in junk_roots() {
        let mut found = Vec::new();
        walk_regular_files(&root, &ext_filter, &mut found);
        let cat_count = found.len();
        let cat_bytes: u64 = found.iter().map(|(_, s)| *s).sum();
        total_files += cat_count;
        total_bytes += cat_bytes;

        categories.push(JunkCategorySummary {
            id: id.clone(),
            label,
            file_count: cat_count,
            total_bytes: cat_bytes,
            total_fmt: format_bytes(cat_bytes),
        });

        for (p, sz) in found {
            all_items.push(JunkFileItem {
                category: id.clone(),
                path: p.to_string_lossy().replace('\\', "/"),
                bytes: sz,
                size_fmt: format_bytes(sz),
            });
        }
    }

    all_items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.path.cmp(&b.path)));
    all_items.truncate(150);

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

    for (id, _label, root, ext_filter) in junk_roots() {
        if let Some(ref allow) = selected_categories {
            if !allow.iter().any(|c| c == &id) {
                continue;
            }
        }
        let mut found = Vec::new();
        walk_regular_files(&root, &ext_filter, &mut found);
        for (path, size) in found {
            match fs::remove_file(&path) {
                Ok(()) => {
                    deleted_files += 1;
                    deleted_bytes += size;
                }
                Err(_) => skipped_files += 1,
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

pub fn apply_ram_boost(sys: &mut System) -> BoostResult {
    sys.refresh_memory();
    let ram_before = sys.used_memory();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());

    let own_pid = std::process::id();
    let mut trimmed_count = 0usize;
    let mut skipped_count = 0usize;

    for (pid, proc_info) in sys.processes() {
        let pid_u32 = pid.as_u32();
        let name = proc_info.name().to_string_lossy();
        if pid_u32 == own_pid || is_protected_process(&name) {
            continue;
        }
        // SAFETY: OpenProcess returns either null or a valid handle; EmptyWorkingSet is invoked
        // on valid handles and CloseHandle always frees the handle before continuing.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid_u32);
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

pub fn run_health_check(startup_enabled_count: usize) -> HealthCheckReport {
    let junk = scan_junk();
    let mut issues = Vec::new();
    let mut score: i32 = 100;

    if junk.total_bytes >= 500 * 1024 * 1024 {
        score -= 18;
        issues.push(HealthIssue {
            severity: "HIGH".into(),
            area: "Junk Files".into(),
            title: format!("{} of temporary/cache files detected", junk.total_fmt),
            detail: format!(
                "{} files across temp & browser caches can be safely cleaned.",
                junk.total_files
            ),
        });
    } else if junk.total_bytes >= 100 * 1024 * 1024 {
        score -= 8;
        issues.push(HealthIssue {
            severity: "WARN".into(),
            area: "Junk Files".into(),
            title: format!("{} of junk files ready to clean", junk.total_fmt),
            detail: format!("{} files found in safe cleanup folders.", junk.total_files),
        });
    } else {
        issues.push(HealthIssue {
            severity: "OK".into(),
            area: "Junk Files".into(),
            title: "Temp & cache folders are clean".into(),
            detail: format!(
                "Only {} ({} files) found.",
                junk.total_fmt, junk.total_files
            ),
        });
    }

    if startup_enabled_count >= 10 {
        score -= 12;
        issues.push(HealthIssue {
            severity: "WARN".into(),
            area: "Startup".into(),
            title: format!("{startup_enabled_count} enabled startup items may slow boot"),
            detail: "Open Apps & Startup to disable non-essential auto-launch apps.".into(),
        });
    } else {
        issues.push(HealthIssue {
            severity: "OK".into(),
            area: "Startup".into(),
            title: format!("{startup_enabled_count} startup item(s) enabled"),
            detail: "Startup load is within healthy range.".into(),
        });
    }

    let pending_reboot = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
        )
        .is_ok();
    if pending_reboot {
        score -= 10;
        issues.push(HealthIssue {
            severity: "WARN".into(),
            area: "Windows Update".into(),
            title: "Pending Windows Update restart".into(),
            detail: "Restart Windows to finish installing pending updates.".into(),
        });
    } else {
        issues.push(HealthIssue {
            severity: "OK".into(),
            area: "Windows Update".into(),
            title: "No pending update reboot".into(),
            detail: "Windows Update reboot flag is clear.".into(),
        });
    }

    let wu_status = run_powershell("(Get-Service wuauserv -EA SilentlyContinue).Status")
        .unwrap_or_else(|_| "Unknown".into());

    if let Ok(disks) = Disks::new_with_refreshed_list() {
        if let Some(c_drive) = disks.iter().next() {
            let used_pct = pct_u32(
                c_drive
                    .total_space()
                    .saturating_sub(c_drive.available_space()),
                c_drive.total_space(),
            );
            if used_pct >= 88 {
                score -= 20;
                issues.push(HealthIssue {
                    severity: "HIGH".into(),
                    area: "Storage".into(),
                    title: format!(
                        "Low free space on {} ({used_pct}% used)",
                        c_drive.mount_point().to_string_lossy()
                    ),
                    detail: format!(
                        "Only {} free. Use Storage Management to find large/duplicate files.",
                        format_bytes(c_drive.available_space())
                    ),
                });
            } else {
                issues.push(HealthIssue {
                    severity: "OK".into(),
                    area: "Storage".into(),
                    title: format!("System drive healthy ({used_pct}% used)"),
                    detail: format!(
                        "{} free of {}.",
                        format_bytes(c_drive.available_space()),
                        format_bytes(c_drive.total_space())
                    ),
                });
            }
        }
    }

    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let final_score = score.clamp(10, 100) as u32;
    let mut report_text = format!(
        "VoltCare v3.0.0 — System Health Check Report\nGenerated: {now}\nHealth Score: {final_score}/100\nJunk Files: {} ({} files)\nEnabled Startup Apps: {startup_enabled_count}\nWindows Update Service: {wu_status} | Pending Reboot: {pending_reboot}\n\nFindings:\n",
        junk.total_fmt, junk.total_files
    );
    for it in &issues {
        report_text.push_str(&format!(
            "- [{}] {}: {} — {}\n",
            it.severity, it.area, it.title, it.detail
        ));
    }

    HealthCheckReport {
        generated_at: now,
        score: final_score,
        junk_files: junk.total_files,
        junk_fmt: junk.total_fmt,
        startup_enabled: startup_enabled_count,
        pending_reboot,
        windows_update_service: wu_status,
        issues,
        report_text,
    }
}

const TASK_NAME: &str = "VoltCare-AutoMaintenance";

pub fn get_schedule_status() -> ScheduleStatus {
    match run_hidden("schtasks.exe", &["/Query", "/TN", TASK_NAME, "/FO", "LIST"]) {
        Ok(out) => {
            let next_run = out
                .lines()
                .find(|l| l.to_ascii_lowercase().contains("next run"))
                .unwrap_or("Scheduled")
                .trim()
                .to_string();
            ScheduleStatus {
                enabled: true,
                task_name: TASK_NAME.into(),
                schedule: "Weekly (Sundays 03:00)".into(),
                detail: next_run,
            }
        }
        Err(_) => ScheduleStatus {
            enabled: false,
            task_name: TASK_NAME.into(),
            schedule: "Disabled".into(),
            detail: "Not scheduled in Windows Task Scheduler.".into(),
        },
    }
}

pub fn set_auto_cleanup_schedule(enable: bool, frequency: &str) -> Result<ScheduleStatus, String> {
    if !enable {
        let _ = run_hidden("schtasks.exe", &["/Delete", "/TN", TASK_NAME, "/F"]);
        return Ok(get_schedule_status());
    }
    let sc = match frequency {
        "DAILY" => "DAILY",
        "MONTHLY" => "MONTHLY",
        _ => "WEEKLY",
    };
    let clean_cmd = r#"powershell.exe -NoProfile -WindowStyle Hidden -Command "Get-ChildItem $env:TEMP -File -EA SilentlyContinue | Remove-Item -Force -EA SilentlyContinue""#;
    run_hidden(
        "schtasks.exe",
        &[
            "/Create", "/F", "/SC", sc, "/ST", "03:00", "/TN", TASK_NAME, "/TR", clean_cmd,
        ],
    )?;
    Ok(get_schedule_status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_binary_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MiB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GiB");
    }

    #[test]
    fn ext_filter_matching() {
        assert!(matches_ext_filter(Path::new("a.log"), "*"));
        assert!(matches_ext_filter(Path::new("a.LOG"), ".log,.tmp"));
        assert!(!matches_ext_filter(Path::new("a.png"), ".log,.tmp"));
    }

    #[test]
    fn protected_process_matching() {
        assert!(is_protected_process("LSASS.EXE"));
        assert!(is_protected_process("voltcare.exe"));
        assert!(!is_protected_process("chrome.exe"));
    }
}
