// VoltCare — 100% Offline Windows PC Manager Desktop App
// Author: YounesBDz (https://github.com/YounesBDz)
// Repository: https://github.com/YounesBDz/voltcare
// License: MIT

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;

use core::{
    analyze_disk, apply_ram_boost, clean_junk, collect_dashboard, is_elevated, kill_process,
    list_processes, list_startup_entries, quick_disk_paths, run_hidden, scan_junk,
    toggle_startup_entry, BoostResult, DashboardSnapshot, DiskAnalysisReport, JunkCleanResult,
    JunkScanReport, ProcessEntry, QuickPath, StartupEntry,
};
use std::sync::Mutex;
use sysinfo::System;
use tauri::State;

struct AppState {
    sys: Mutex<System>,
    is_admin: bool,
}

#[tauri::command]
fn get_dashboard(state: State<'_, AppState>) -> DashboardSnapshot {
    let mut sys = state.sys.lock().unwrap_or_else(|e| e.into_inner());
    collect_dashboard(&mut sys, state.is_admin)
}

#[tauri::command]
fn run_junk_scan() -> JunkScanReport {
    scan_junk()
}

#[tauri::command]
fn run_junk_clean(categories: Option<Vec<String>>) -> JunkCleanResult {
    clean_junk(categories)
}

#[tauri::command]
fn get_startup_entries() -> Vec<StartupEntry> {
    list_startup_entries()
}

#[tauri::command]
fn set_startup_entry(id: String, enable: bool) -> Result<String, String> {
    toggle_startup_entry(&id, enable)
}

#[tauri::command]
fn get_processes(state: State<'_, AppState>) -> Vec<ProcessEntry> {
    let mut sys = state.sys.lock().unwrap_or_else(|e| e.into_inner());
    list_processes(&mut sys)
}

#[tauri::command]
fn terminate_process(pid: u32, state: State<'_, AppState>) -> Result<String, String> {
    let mut sys = state.sys.lock().unwrap_or_else(|e| e.into_inner());
    kill_process(&mut sys, pid)
}

#[tauri::command]
fn boost_memory(state: State<'_, AppState>) -> BoostResult {
    let mut sys = state.sys.lock().unwrap_or_else(|e| e.into_inner());
    apply_ram_boost(&mut sys)
}

#[tauri::command]
fn get_quick_paths() -> Vec<QuickPath> {
    quick_disk_paths()
}

#[tauri::command]
fn scan_disk_path(path: String) -> Result<DiskAnalysisReport, String> {
    analyze_disk(&path)
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/YounesBDz") {
        return Err("Only official VoltCare GitHub URLs can be opened.".into());
    }
    run_hidden("cmd.exe", &["/C", "start", "", &url])?;
    Ok(())
}

#[tauri::command]
fn relaunch_as_admin(app: tauri::AppHandle) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Cannot locate executable: {e}"))?;
    let exe_str = exe.to_string_lossy().replace('\'', "''");
    let cmd = format!("Start-Process -FilePath '{exe_str}' -Verb RunAs");
    run_hidden(
        "powershell.exe",
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &cmd],
    )?;
    app.exit(0);
    Ok(())
}

fn main() {
    let mut sys = System::new_all().expect("failed to initialize system monitor");
    sys.refresh_all();
    let admin = is_elevated();

    tauri::Builder::default()
        .manage(AppState {
            sys: Mutex::new(sys),
            is_admin: admin,
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard,
            run_junk_scan,
            run_junk_clean,
            get_startup_entries,
            set_startup_entry,
            get_processes,
            terminate_process,
            boost_memory,
            get_quick_paths,
            scan_disk_path,
            open_external_url,
            relaunch_as_admin,
        ])
        .run(tauri::generate_context!())
        .expect("error while running VoltCare");
}
