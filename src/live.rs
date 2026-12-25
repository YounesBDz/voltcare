//! Live Windows backend: real memory, disks, processes, startup entries and junk paths.
//!
//! Only compiled on Windows (`#[cfg(windows)]` in `lib.rs`); other platforms use
//! `live_stub.rs` and fixture mode (`--root`).

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sysinfo::{Disks, Pid, System};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE, TerminateProcess,
};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE};
use winreg::types::FromRegValue;
use winreg::{HKEY, RegKey, RegValue};

use crate::backend::{AppError, Backend, StartupChange, TrimCounts};
use crate::format::display_path;
use crate::junk::JunkCategory;
use crate::model::{DiskInfo, MemoryInfo, ProcessInfo, StartupInfo, StartupScope, SystemInfo};

/// Prefix added to a Run registry value name to mark it disabled.
const DISABLED_REG_PREFIX: &str = "voltcare-disabled:";
/// Suffix added to a Startup folder file name to mark it disabled.
const DISABLED_FILE_SUFFIX: &str = ".voltcare-disabled";
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_FOLDER_REL: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

pub struct LiveBackend;

impl Backend for LiveBackend {
    fn self_pid(&self) -> Option<u32> {
        Some(std::process::id())
    }

    fn default_disk_dir(&self) -> Result<(PathBuf, String), AppError> {
        let cwd = std::env::current_dir().map_err(|err| {
            AppError::runtime(format!("cannot determine current directory: {err}"))
        })?;
        let display = display_path(&cwd);
        Ok((cwd, display))
    }

    fn junk_dirs(&self) -> Vec<(JunkCategory, PathBuf)> {
        live_junk_dirs(|name| std::env::var_os(name))
    }

    fn system(&self) -> Result<SystemInfo, AppError> {
        collect_system()
    }

    fn set_startup(&self, id: &str, enabled: bool) -> Result<StartupChange, AppError> {
        set_startup_entry(id, enabled)
    }

    fn kill_process(&self, pid: u32) -> Result<ProcessInfo, AppError> {
        kill_process(pid)
    }

    fn trim_processes(&self, candidates: &[ProcessInfo]) -> Result<TrimCounts, AppError> {
        Ok(trim_working_sets(candidates))
    }
}

// ---------------------------------------------------------------- junk directories

fn live_junk_dirs<F>(mut lookup: F) -> Vec<(JunkCategory, PathBuf)>
where
    F: FnMut(&str) -> Option<OsString>,
{
    let mut dirs = Vec::new();
    if let Some(temp) = lookup("TEMP")
        && !temp.is_empty()
    {
        dirs.push((JunkCategory::UserTemp, PathBuf::from(temp)));
    }
    if let Some(root) = lookup("SystemRoot").or_else(|| lookup("windir"))
        && !root.is_empty()
    {
        dirs.push((JunkCategory::SystemTemp, PathBuf::from(root).join("Temp")));
    }
    let drive = lookup("SystemDrive")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| OsString::from("C:"));
    let drive_text = drive.to_string_lossy();
    let drive_text = drive_text.trim_end_matches(['\\', '/']);
    dirs.push((
        JunkCategory::RecycleBin,
        PathBuf::from(format!("{drive_text}\\$Recycle.Bin")),
    ));
    if let Some(local) = lookup("LOCALAPPDATA")
        && !local.is_empty()
    {
        let local = PathBuf::from(local);
        dirs.push((
            JunkCategory::ChromeCache,
            local
                .join("Google")
                .join("Chrome")
                .join("User Data")
                .join("Default")
                .join("Cache"),
        ));
        dirs.push((
            JunkCategory::EdgeCache,
            local
                .join("Microsoft")
                .join("Edge")
                .join("User Data")
                .join("Default")
                .join("Cache"),
        ));
    }
    dirs
}

// ---------------------------------------------------------------- system snapshot

fn collect_system() -> Result<SystemInfo, AppError> {
    let system = System::new_all()
        .map_err(|err| AppError::runtime(format!("failed to read system information: {err}")))?;
    let memory = MemoryInfo {
        total_bytes: system.total_memory(),
        used_bytes: system.used_memory(),
    };

    let disks = Disks::new_with_refreshed_list()
        .map_err(|err| AppError::runtime(format!("failed to list disks: {err}")))?;
    let mut disk_infos: Vec<DiskInfo> = (&disks)
        .into_iter()
        .map(|disk| DiskInfo {
            mount: disk.mount_point().to_string_lossy().into_owned(),
            total_bytes: disk.total_space(),
            free_bytes: disk.available_space(),
        })
        .collect();
    disk_infos.sort_by(|a, b| a.mount.cmp(&b.mount));

    let mut processes: Vec<ProcessInfo> = system
        .processes()
        .iter()
        .map(|(pid, process)| ProcessInfo {
            pid: pid.as_u32(),
            name: process.name().to_string_lossy().into_owned(),
            memory_bytes: process.memory(),
        })
        .collect();
    processes.sort_by(|a, b| {
        b.memory_bytes
            .cmp(&a.memory_bytes)
            .then_with(|| a.pid.cmp(&b.pid))
    });

    let startup = enumerate_startup()?;
    Ok(SystemInfo {
        memory,
        disks: disk_infos,
        processes,
        startup,
    })
}

// ---------------------------------------------------------------- startup entries

#[derive(Debug, Clone)]
enum StartupLocation {
    Registry {
        hive: HKEY,
        stored_name: String,
    },
    Folder {
        folder: PathBuf,
        stored_name: String,
    },
}

#[derive(Debug, Clone)]
struct FoundStartup {
    info: StartupInfo,
    location: StartupLocation,
}

/// Split a stored registry value name into its original name and enabled state.
fn split_registry_name(stored: &str) -> Option<(String, bool)> {
    match stored.strip_prefix(DISABLED_REG_PREFIX) {
        Some("") => None,
        Some(original) => Some((original.to_string(), false)),
        None => Some((stored.to_string(), true)),
    }
}

/// Registry value name to store for a startup entry in the given state.
fn stored_registry_name(original: &str, enabled: bool) -> String {
    if enabled {
        original.to_string()
    } else {
        format!("{DISABLED_REG_PREFIX}{original}")
    }
}

/// Split a stored Startup folder file name into its original name and enabled state.
fn split_file_name(stored: &str) -> Option<(String, bool)> {
    match stored.strip_suffix(DISABLED_FILE_SUFFIX) {
        Some("") => None,
        Some(original) => Some((original.to_string(), false)),
        None => Some((stored.to_string(), true)),
    }
}

/// Startup folder file name to store for a startup entry in the given state.
fn stored_file_name(original: &str, enabled: bool) -> String {
    if enabled {
        original.to_string()
    } else {
        format!("{original}{DISABLED_FILE_SUFFIX}")
    }
}

/// Convert a Run registry value to the command line shown to the user.
fn reg_value_to_string(value: &RegValue<'_>) -> Option<String> {
    if let Ok(text) = String::from_reg_value(value) {
        return Some(text);
    }
    if let Ok(number) = u32::from_reg_value(value) {
        return Some(number.to_string());
    }
    if let Ok(number) = u64::from_reg_value(value) {
        return Some(number.to_string());
    }
    None
}

fn enumerate_registry(
    hive: HKEY,
    scope: StartupScope,
    found: &mut Vec<FoundStartup>,
) -> Result<(), AppError> {
    let key = match RegKey::predef(hive).open_subkey_with_flags(RUN_KEY_PATH, KEY_READ) {
        Ok(key) => key,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(AppError::runtime(format!(
                "cannot read startup registry key: {err}"
            )));
        }
    };
    for item in key.enum_values() {
        let (stored_name, value) = item.map_err(|err| {
            AppError::runtime(format!("cannot read startup registry values: {err}"))
        })?;
        let Some((original_name, enabled)) = split_registry_name(&stored_name) else {
            continue;
        };
        let Some(command) = reg_value_to_string(&value) else {
            continue;
        };
        let info = StartupInfo {
            id: format!("{}:{original_name}", scope.as_str()),
            name: original_name,
            command,
            scope,
            enabled,
        };
        found.push(FoundStartup {
            info,
            location: StartupLocation::Registry { hive, stored_name },
        });
    }
    Ok(())
}

fn enumerate_folder(
    folder: Option<&Path>,
    scope: StartupScope,
    found: &mut Vec<FoundStartup>,
) -> Result<(), AppError> {
    let Some(folder) = folder else {
        return Ok(());
    };
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(AppError::runtime(format!(
                "cannot read startup folder: {err}"
            )));
        }
    };
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let stored_name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            continue;
        }
        let Some((original_name, enabled)) = split_file_name(&stored_name) else {
            continue;
        };
        // desktop.ini is Explorer's folder view metadata, never a startup program.
        if original_name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let info = StartupInfo {
            id: format!("{}:{original_name}", scope.as_str()),
            command: display_path(&folder.join(&original_name)),
            name: original_name,
            scope,
            enabled,
        };
        found.push(FoundStartup {
            info,
            location: StartupLocation::Folder {
                folder: folder.to_path_buf(),
                stored_name,
            },
        });
    }
    Ok(())
}

fn startup_folders<F>(mut lookup: F) -> (Option<PathBuf>, Option<PathBuf>)
where
    F: FnMut(&str) -> Option<OsString>,
{
    let user = lookup("APPDATA")
        .filter(|value| !value.is_empty())
        .map(|value| PathBuf::from(value).join(STARTUP_FOLDER_REL));
    let common = lookup("ProgramData")
        .filter(|value| !value.is_empty())
        .map(|value| PathBuf::from(value).join(STARTUP_FOLDER_REL));
    (user, common)
}

fn enumerate_all_startup() -> Result<Vec<FoundStartup>, AppError> {
    let mut found = Vec::new();
    enumerate_registry(HKEY_CURRENT_USER, StartupScope::HkcuRun, &mut found)?;
    enumerate_registry(HKEY_LOCAL_MACHINE, StartupScope::HklmRun, &mut found)?;
    let (user_folder, common_folder) = startup_folders(|name| std::env::var_os(name));
    enumerate_folder(
        user_folder.as_deref(),
        StartupScope::UserStartup,
        &mut found,
    )?;
    enumerate_folder(
        common_folder.as_deref(),
        StartupScope::CommonStartup,
        &mut found,
    )?;
    Ok(found)
}

fn enumerate_startup() -> Result<Vec<StartupInfo>, AppError> {
    Ok(enumerate_all_startup()?
        .into_iter()
        .map(|found| found.info)
        .collect())
}

fn set_startup_entry(id: &str, enabled: bool) -> Result<StartupChange, AppError> {
    let found = enumerate_all_startup()?;
    let Some(target) = found.into_iter().find(|entry| entry.info.id == id) else {
        return Err(AppError::runtime(format!("startup entry not found: {id}")));
    };
    if target.info.enabled == enabled {
        return Ok(StartupChange {
            id: id.to_string(),
            enabled,
            changed: false,
        });
    }
    match target.location {
        StartupLocation::Registry { hive, stored_name } => {
            toggle_registry(hive, &stored_name, enabled)?;
        }
        StartupLocation::Folder {
            folder,
            stored_name,
        } => {
            toggle_folder(&folder, &stored_name, enabled)?;
        }
    }
    Ok(StartupChange {
        id: id.to_string(),
        enabled,
        changed: true,
    })
}

fn toggle_registry(hive: HKEY, stored_name: &str, enabled: bool) -> Result<(), AppError> {
    let Some((original_name, currently_enabled)) = split_registry_name(stored_name) else {
        return Err(AppError::runtime(
            "failed to update startup entry: empty value name",
        ));
    };
    if currently_enabled == enabled {
        return Ok(());
    }
    let update = || -> io::Result<()> {
        let key =
            RegKey::predef(hive).open_subkey_with_flags(RUN_KEY_PATH, KEY_READ | KEY_SET_VALUE)?;
        let raw = key.get_raw_value(stored_name)?;
        let new_name = stored_registry_name(&original_name, enabled);
        key.set_raw_value(&new_name, &raw)?;
        if let Err(err) = key.delete_value(stored_name) {
            // Roll back: drop the new value so the entry stays reachable under its old name.
            let _ = key.delete_value(&new_name);
            return Err(err);
        }
        Ok(())
    };
    update().map_err(|err| {
        AppError::runtime(format!(
            "failed to update startup entry '{original_name}': {err}"
        ))
    })
}

fn toggle_folder(folder: &Path, stored_name: &str, enabled: bool) -> Result<(), AppError> {
    let Some((original_name, currently_enabled)) = split_file_name(stored_name) else {
        return Err(AppError::runtime(
            "failed to update startup entry: empty file name",
        ));
    };
    if currently_enabled == enabled {
        return Ok(());
    }
    let from = folder.join(stored_name);
    let to = folder.join(stored_file_name(&original_name, enabled));
    fs::rename(&from, &to).map_err(|err| {
        AppError::runtime(format!(
            "failed to update startup entry '{original_name}': {err}"
        ))
    })
}

// ---------------------------------------------------------------- processes

fn kill_error(pid: u32, err: &io::Error) -> AppError {
    AppError::runtime(format!("failed to kill process {pid}: {err}"))
}

fn kill_process(pid: u32) -> Result<ProcessInfo, AppError> {
    if pid == std::process::id() {
        return Err(AppError::runtime("cannot kill the voltcare process itself"));
    }
    let system = System::new_all()
        .map_err(|err| AppError::runtime(format!("failed to read system information: {err}")))?;
    let process = system
        .process(Pid::from_u32(pid))
        .ok_or_else(|| AppError::runtime(format!("process not found: {pid}")))?;
    let info = ProcessInfo {
        pid,
        name: process.name().to_string_lossy().into_owned(),
        memory_bytes: process.memory(),
    };

    // SAFETY: OpenProcess only reads the given pid and access flags; the returned handle is
    // checked for null before it is used.
    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if handle.is_null() {
        return Err(kill_error(pid, &io::Error::last_os_error()));
    }
    // SAFETY: `handle` is a valid, owned process handle returned by OpenProcess above.
    let terminated = unsafe { TerminateProcess(handle, 1) };
    let outcome = if terminated == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    };
    // SAFETY: `handle` is not used again after this call and was opened by this function.
    unsafe { CloseHandle(handle) };
    outcome.map_err(|err| kill_error(pid, &err))?;
    Ok(info)
}

fn trim_working_sets(candidates: &[ProcessInfo]) -> TrimCounts {
    let mut counts = TrimCounts::default();
    for candidate in candidates {
        // SAFETY: OpenProcess only takes a pid and access flags; the handle is checked for
        // null before use.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA,
                0,
                candidate.pid,
            )
        };
        if handle.is_null() {
            counts.skipped += 1;
            continue;
        }
        // SAFETY: `handle` is a valid process handle opened by this function.
        let trimmed = unsafe { EmptyWorkingSet(handle) };
        // SAFETY: `handle` is not used again after it is closed.
        unsafe { CloseHandle(handle) };
        if trimmed != 0 {
            counts.trimmed += 1;
        } else {
            counts.skipped += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;
    use std::borrow::Cow;
    use winreg::enums::RegType;

    fn reg_sz(text: &str) -> RegValue<'static> {
        let mut bytes = Vec::new();
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes.extend_from_slice(&[0, 0]);
        RegValue {
            bytes: Cow::Owned(bytes),
            vtype: RegType::REG_SZ,
        }
    }

    #[test]
    fn registry_disabled_marker_round_trips() {
        assert_eq!(
            split_registry_name("Spotify"),
            Some(("Spotify".into(), true))
        );
        assert_eq!(
            split_registry_name("voltcare-disabled:Spotify"),
            Some(("Spotify".into(), false))
        );
        assert_eq!(split_registry_name("voltcare-disabled:"), None);
        assert_eq!(
            stored_registry_name("Spotify", false),
            "voltcare-disabled:Spotify"
        );
        assert_eq!(stored_registry_name("Spotify", true), "Spotify");
    }

    #[test]
    fn folder_disabled_marker_round_trips() {
        assert_eq!(
            split_file_name("OneDrive.lnk"),
            Some(("OneDrive.lnk".into(), true))
        );
        assert_eq!(
            split_file_name("OneDrive.lnk.voltcare-disabled"),
            Some(("OneDrive.lnk".into(), false))
        );
        assert_eq!(split_file_name(".voltcare-disabled"), None);
        assert_eq!(
            stored_file_name("OneDrive.lnk", false),
            "OneDrive.lnk.voltcare-disabled"
        );
        assert_eq!(stored_file_name("OneDrive.lnk", true), "OneDrive.lnk");
    }

    #[test]
    fn registry_values_convert_to_command_strings() {
        assert_eq!(
            reg_value_to_string(&reg_sz(r"C:\Apps\Start.exe --minimized")),
            Some(r"C:\Apps\Start.exe --minimized".to_string())
        );
        assert_eq!(reg_value_to_string(&reg_sz("")), Some(String::new()));
        let dword = RegValue {
            bytes: Cow::Owned(42u32.to_le_bytes().to_vec()),
            vtype: RegType::REG_DWORD,
        };
        assert_eq!(reg_value_to_string(&dword), Some("42".to_string()));
        let binary = RegValue {
            bytes: Cow::Owned(vec![1, 2, 3]),
            vtype: RegType::REG_BINARY,
        };
        assert_eq!(reg_value_to_string(&binary), None);
    }

    #[test]
    fn junk_directories_come_from_the_environment() {
        let dirs = live_junk_dirs(|name| match name {
            "TEMP" => Some(OsString::from(r"C:\Users\User\AppData\Local\Temp")),
            "SystemRoot" => Some(OsString::from(r"C:\Windows")),
            "SystemDrive" => Some(OsString::from("D:")),
            "LOCALAPPDATA" => Some(OsString::from(r"C:\Users\User\AppData\Local")),
            _ => None,
        });
        let local = PathBuf::from(r"C:\Users\User\AppData\Local");
        assert_eq!(
            dirs,
            vec![
                (
                    JunkCategory::UserTemp,
                    PathBuf::from(r"C:\Users\User\AppData\Local\Temp")
                ),
                (JunkCategory::SystemTemp, PathBuf::from(r"C:\Windows\Temp")),
                (JunkCategory::RecycleBin, PathBuf::from(r"D:\$Recycle.Bin")),
                (
                    JunkCategory::ChromeCache,
                    local
                        .join("Google")
                        .join("Chrome")
                        .join("User Data")
                        .join("Default")
                        .join("Cache")
                ),
                (
                    JunkCategory::EdgeCache,
                    local
                        .join("Microsoft")
                        .join("Edge")
                        .join("User Data")
                        .join("Default")
                        .join("Cache")
                ),
            ]
        );
    }

    #[test]
    fn junk_directory_fallbacks() {
        // No variables at all: only the recycle bin on the default system drive.
        let dirs = live_junk_dirs(|_| None);
        assert_eq!(
            dirs,
            vec![(JunkCategory::RecycleBin, PathBuf::from(r"C:\$Recycle.Bin"))]
        );

        // windir is accepted when SystemRoot is missing; a trailing slash on the drive is fine.
        let dirs = live_junk_dirs(|name| match name {
            "windir" => Some(OsString::from(r"E:\WinNT")),
            "SystemDrive" => Some(OsString::from(r"E:\")),
            "TEMP" => Some(OsString::new()),
            _ => None,
        });
        assert_eq!(
            dirs,
            vec![
                (
                    JunkCategory::SystemTemp,
                    PathBuf::from(r"E:\WinNT").join("Temp")
                ),
                (JunkCategory::RecycleBin, PathBuf::from(r"E:\$Recycle.Bin")),
            ]
        );
    }

    #[test]
    fn startup_folder_paths_come_from_the_environment() {
        let (user, common) = startup_folders(|name| match name {
            "APPDATA" => Some(OsString::from(r"C:\Users\User\AppData\Roaming")),
            "ProgramData" => Some(OsString::from(r"C:\ProgramData")),
            _ => None,
        });
        let user_dir = user.unwrap();
        let common_dir = common.unwrap();
        assert_eq!(
            user_dir,
            PathBuf::from(r"C:\Users\User\AppData\Roaming")
                .join(r"Microsoft\Windows\Start Menu\Programs\Startup")
        );
        assert_eq!(
            common_dir,
            PathBuf::from(r"C:\ProgramData").join(r"Microsoft\Windows\Start Menu\Programs\Startup")
        );

        let (user, common) = startup_folders(|_| None);
        assert!(user.is_none());
        assert!(common.is_none());
    }

    #[test]
    fn folder_entries_are_listed_and_toggled_by_rename() {
        let temp = TempDir::new("live-startup");
        let folder = temp.path();
        fs::write(folder.join("OneDrive.lnk"), b"shortcut").unwrap();
        fs::write(folder.join("OldApp.lnk.voltcare-disabled"), b"shortcut").unwrap();
        fs::write(folder.join(".voltcare-disabled"), b"ignored").unwrap();
        fs::write(folder.join("desktop.ini"), b"[.ShellClassInfo]").unwrap();
        fs::write(folder.join("Desktop.INI"), b"[.ShellClassInfo]").unwrap();
        fs::create_dir(folder.join("Nested")).unwrap();

        let mut found = Vec::new();
        enumerate_folder(Some(folder), StartupScope::UserStartup, &mut found).unwrap();
        found.sort_by(|a, b| a.info.id.cmp(&b.info.id));
        assert_eq!(found.len(), 2);

        let old = &found[0];
        assert_eq!(old.info.id, "user-startup:OldApp.lnk");
        assert_eq!(old.info.name, "OldApp.lnk");
        assert_eq!(old.info.scope, StartupScope::UserStartup);
        assert!(!old.info.enabled);
        assert_eq!(old.info.command, display_path(&folder.join("OldApp.lnk")));
        let one = &found[1];
        assert_eq!(one.info.id, "user-startup:OneDrive.lnk");
        assert_eq!(one.info.name, "OneDrive.lnk");
        assert!(one.info.enabled);
        assert_eq!(one.info.command, display_path(&folder.join("OneDrive.lnk")));

        // Disable: the file gets the suffix, the enabled name disappears.
        toggle_folder(folder, "OneDrive.lnk", false).unwrap();
        assert!(!folder.join("OneDrive.lnk").exists());
        assert!(folder.join("OneDrive.lnk.voltcare-disabled").exists());

        // Enable: the file name is restored.
        toggle_folder(folder, "OneDrive.lnk.voltcare-disabled", true).unwrap();
        assert!(folder.join("OneDrive.lnk").exists());
        assert!(!folder.join("OneDrive.lnk.voltcare-disabled").exists());

        // OldApp.lnk.voltcare-disabled was not touched by the toggles above.
        assert!(folder.join("OldApp.lnk.voltcare-disabled").exists());

        // No-op toggle leaves the file alone; a missing source is a runtime error.
        toggle_folder(folder, "OneDrive.lnk", true).unwrap();
        let err = toggle_folder(folder, "missing.lnk", false).unwrap_err();
        assert_eq!(err.exit_code(), 1);
        assert!(
            err.message()
                .starts_with("failed to update startup entry 'missing.lnk':")
        );
    }
}
