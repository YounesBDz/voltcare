// VoltCare v3.0 — Application Management (Installed Apps, Uninstall, Leftover Scan, Startup, Processes)
// Author: YounesBDz (https://github.com/YounesBDz)
// Repository: https://github.com/YounesBDz/voltcare
// License: MIT

use crate::core::{
    format_bytes, is_protected_process, is_reparse_or_symlink, run_hidden, ProcessEntry,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use winreg::enums::*;
use winreg::RegKey;

const DISABLED_REG_PREFIX: &str = "voltcare-disabled:";
const DISABLED_FILE_SUFFIX: &str = ".voltcare-disabled";
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size_kb: u64,
    pub size_fmt: String,
    pub install_location: String,
    pub uninstall_string: String,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeftoverEntry {
    pub path: String,
    pub size_fmt: String,
    pub bytes: u64,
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

fn read_uninstall_hive(
    root: winreg::HKEY,
    subkey: &str,
    scope: &str,
    seen: &mut HashSet<String>,
    out: &mut Vec<InstalledApp>,
) {
    let Ok(key) = RegKey::predef(root).open_subkey_with_flags(subkey, KEY_READ) else {
        return;
    };
    for name in key.enum_keys().flatten() {
        let Ok(app_key) = key.open_subkey_with_flags(&name, KEY_READ) else {
            continue;
        };
        let display_name: String = match app_key.get_value("DisplayName") {
            Ok(v) => v,
            Err(_) => continue,
        };
        let trimmed = display_name.trim().to_string();
        if trimmed.is_empty() {
            continue;
        }
        let sys_comp: u32 = app_key.get_value("SystemComponent").unwrap_or(0);
        if sys_comp == 1 {
            continue;
        }
        let uninstall: String = app_key.get_value("UninstallString").unwrap_or_default();
        if uninstall.trim().is_empty() {
            continue;
        }
        let dedup = trimmed.to_ascii_lowercase();
        if !seen.insert(dedup) {
            continue;
        }
        let publisher: String = app_key
            .get_value("Publisher")
            .unwrap_or_else(|_| "Unknown".into());
        let version: String = app_key
            .get_value("DisplayVersion")
            .unwrap_or_else(|_| "—".into());
        let size_kb: u64 = app_key.get_value::<u32, _>("EstimatedSize").unwrap_or(0) as u64;
        let install_location: String = app_key.get_value("InstallLocation").unwrap_or_default();

        out.push(InstalledApp {
            name: trimmed,
            publisher,
            version,
            size_kb,
            size_fmt: if size_kb > 0 {
                format_bytes(size_kb * 1024)
            } else {
                "—".into()
            },
            install_location,
            uninstall_string: uninstall,
            scope: scope.into(),
        });
    }
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    read_uninstall_hive(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        "Machine (64-bit)",
        &mut seen,
        &mut apps,
    );
    read_uninstall_hive(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        "Machine (32-bit)",
        &mut seen,
        &mut apps,
    );
    read_uninstall_hive(
        HKEY_CURRENT_USER,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        "Current User",
        &mut seen,
        &mut apps,
    );
    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    apps
}

pub fn launch_uninstaller(uninstall_string: &str) -> Result<String, String> {
    let cmd = uninstall_string.trim();
    if cmd.is_empty() {
        return Err("No uninstall command registered for this application.".into());
    }
    run_hidden("cmd.exe", &["/C", "start", "", cmd])?;
    Ok("Launched application uninstaller.".into())
}

fn safe_folder_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(m) = fs::symlink_metadata(&p) else {
                continue;
            };
            if is_reparse_or_symlink(&m) {
                continue;
            }
            if m.is_dir() {
                stack.push(p);
            } else if m.is_file() {
                total += m.len();
            }
        }
    }
    total
}

fn leftover_roots() -> Vec<PathBuf> {
    ["APPDATA", "LOCALAPPDATA", "ProgramData"]
        .iter()
        .filter_map(|k| std::env::var_os(k).map(PathBuf::from))
        .collect()
}

pub fn scan_app_leftovers(app_name: &str, publisher: &str) -> Vec<LeftoverEntry> {
    let needle = app_name
        .split_whitespace()
        .next()
        .unwrap_or(app_name)
        .trim()
        .to_ascii_lowercase();
    if needle.len() < 3 {
        return Vec::new();
    }
    let pub_needle = publisher
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    let mut found = Vec::new();
    for root in leftover_roots() {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) || !meta.is_dir() {
                continue;
            }
            let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
            // Never suggest Microsoft or Windows core folders
            if fname == "microsoft" || fname == "windows" || fname == "packages" || fname == "temp"
            {
                continue;
            }
            let matched = fname.contains(&needle) || (pub_needle.len() >= 4 && fname == pub_needle);
            if matched {
                let bytes = safe_folder_size(&p);
                found.push(LeftoverEntry {
                    path: p.to_string_lossy().to_string(),
                    size_fmt: format_bytes(bytes),
                    bytes,
                });
            }
        }
    }
    found.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    found
}

pub fn delete_leftover_folder(target: &str) -> Result<String, String> {
    let path = PathBuf::from(target.trim());
    let allowed = leftover_roots().iter().any(|root| {
        path.parent()
            .map(|p| {
                p.to_string_lossy()
                    .eq_ignore_ascii_case(&root.to_string_lossy())
            })
            .unwrap_or(false)
    });
    if !allowed {
        return Err("Safety block: leftover deletion is strictly limited to direct AppData / ProgramData subfolders.".into());
    }
    let meta = fs::symlink_metadata(&path).map_err(|_| "Folder not found.".to_string())?;
    if is_reparse_or_symlink(&meta) || !meta.is_dir() {
        return Err("Refusing to remove symlink or non-directory.".into());
    }
    fs::remove_dir_all(&path).map_err(|e| format!("Failed to remove leftover folder: {e}"))?;
    Ok(format!("Removed leftover folder: {target}"))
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

pub fn list_startup_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    for (root, scope, label, admin) in [
        (HKEY_CURRENT_USER, "hkcu-run", "User Registry", false),
        (HKEY_LOCAL_MACHINE, "hklm-run", "System Registry", true),
    ] {
        if let Ok(key) = RegKey::predef(root).open_subkey_with_flags(RUN_KEY_PATH, KEY_READ) {
            for (raw_name, raw_val) in key.enum_values().flatten() {
                if raw_name.is_empty() {
                    continue;
                }
                let (name, enabled) = match split_reg_disabled(&raw_name) {
                    Some(orig) => (orig.to_string(), false),
                    None => (raw_name, true),
                };
                entries.push(StartupEntry {
                    id: format!("{scope}:{name}"),
                    name,
                    command: raw_val.to_string(),
                    scope: scope.into(),
                    scope_label: label.into(),
                    enabled,
                    requires_admin: admin,
                });
            }
        }
    }

    for (dir_opt, scope, label, admin) in [
        (user_startup_folder(), "user-startup", "User Folder", false),
        (
            common_startup_folder(),
            "common-startup",
            "All Users Folder",
            true,
        ),
    ] {
        if let Some(dir) = dir_opt {
            if let Ok(rd) = fs::read_dir(&dir) {
                for entry in rd.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.eq_ignore_ascii_case("desktop.ini") || fname == DISABLED_FILE_SUFFIX {
                        continue;
                    }
                    let (name, enabled) = match split_file_disabled(&fname) {
                        Some(orig) => (orig.to_string(), false),
                        None => (fname, true),
                    };
                    entries.push(StartupEntry {
                        id: format!("{scope}:{name}"),
                        name,
                        command: entry.path().to_string_lossy().to_string(),
                        scope: scope.into(),
                        scope_label: label.into(),
                        enabled,
                        requires_admin: admin,
                    });
                }
            }
        }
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
                .map_err(|e| format!("Cannot open {scope} key (Admin may be required): {e}"))?;
            let disabled_name = format!("{DISABLED_REG_PREFIX}{name}");
            let (from, to) = if enable {
                (disabled_name.as_str(), name)
            } else {
                (name, disabled_name.as_str())
            };
            let val = key.get_raw_value(from).map_err(|_| {
                format!("Startup entry '{name}' is already in that state or missing.")
            })?;
            key.set_raw_value(to, &val)
                .map_err(|e| format!("Failed to write key: {e}"))?;
            key.delete_value(from)
                .map_err(|e| format!("Failed to remove old key: {e}"))?;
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
            .ok_or_else(|| "Startup folder unavailable.".to_string())?;
            let disabled_name = format!("{name}{DISABLED_FILE_SUFFIX}");
            let (from, to) = if enable {
                (dir.join(&disabled_name), dir.join(name))
            } else {
                (dir.join(name), dir.join(&disabled_name))
            };
            fs::rename(&from, &to).map_err(|e| {
                format!("Failed to toggle startup item (Admin may be required): {e}")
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
            "Failed to terminate {name} (PID {pid}). Try Administrator mode."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_marker_roundtrip() {
        assert_eq!(
            split_reg_disabled("voltcare-disabled:Discord"),
            Some("Discord")
        );
        assert_eq!(
            split_file_disabled("App.lnk.voltcare-disabled"),
            Some("App.lnk")
        );
    }
}
