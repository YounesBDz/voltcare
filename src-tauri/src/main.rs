// VoltCare v3.0 — Complete Windows 10/11 PC Manager Alternative (Rust + Tauri v2)
// Author: YounesBDz (https://github.com/YounesBDz)
// Repository: https://github.com/YounesBDz/voltcare
// License: MIT

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod core;
mod security_repair;
mod storage;

use apps::{
    delete_leftover_folder, kill_process, launch_uninstaller, list_installed_apps, list_processes,
    list_startup_entries, scan_app_leftovers, toggle_startup_entry, InstalledApp, LeftoverEntry,
    StartupEntry,
};
use chrono::Local;
use core::{
    apply_ram_boost, clean_junk, collect_dashboard, get_schedule_status, is_elevated,
    load_custom_rules, run_health_check, run_hidden, save_custom_rules, scan_junk,
    set_auto_cleanup_schedule, BoostResult, CustomCleanupRule, DashboardSnapshot,
    HealthCheckReport, JunkCleanResult, JunkScanReport, ProcessEntry, ScheduleStatus,
};
use security_repair::{
    create_restore_point, get_security_status, launch_windows_tool, list_restore_points,
    run_defender_action, run_network_diagnostics, run_offline_ocr_clipboard, run_repair_action,
    NetworkDiagResult, RestorePointInfo, SecurityStatus,
};
use std::sync::Mutex;
use std::time::Instant;
use storage::{
    analyze_disk, analyze_downloads, delete_file_confirmed, find_duplicate_files, find_large_files,
    get_storage_sense_enabled, quick_disk_paths, reveal_in_explorer, set_storage_sense_enabled,
    DiskAnalysisReport, DownloadsReport, DuplicateGroup, LargeFileEntry, QuickPath,
};
use sysinfo::{Networks, System};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{LogicalSize, Manager, Size, State, WindowEvent};

struct AppState {
    sys: Mutex<System>,
    networks: Mutex<Networks>,
    last_tick: Mutex<Instant>,
    is_admin: bool,
}

#[tauri::command]
fn get_dashboard(state: State<'_, AppState>) -> DashboardSnapshot {
    let mut sys = state.sys.lock().unwrap_or_else(|e| e.into_inner());
    let mut nets = state.networks.lock().unwrap_or_else(|e| e.into_inner());
    let mut tick = state.last_tick.lock().unwrap_or_else(|e| e.into_inner());
    let elapsed = tick.elapsed().as_secs_f64();
    *tick = Instant::now();
    collect_dashboard(&mut sys, &mut nets, elapsed, state.is_admin)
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
fn get_custom_rules() -> Vec<CustomCleanupRule> {
    load_custom_rules()
}

#[tauri::command]
fn update_custom_rules(rules: Vec<CustomCleanupRule>) -> Result<(), String> {
    save_custom_rules(&rules)
}

#[tauri::command]
fn boost_memory(state: State<'_, AppState>) -> BoostResult {
    let mut sys = state.sys.lock().unwrap_or_else(|e| e.into_inner());
    apply_ram_boost(&mut sys)
}

#[tauri::command]
fn execute_health_check() -> HealthCheckReport {
    let enabled_startup = list_startup_entries().iter().filter(|e| e.enabled).count();
    run_health_check(enabled_startup)
}

#[tauri::command]
fn get_cleanup_schedule() -> ScheduleStatus {
    get_schedule_status()
}

#[tauri::command]
fn set_cleanup_schedule(enable: bool, frequency: String) -> Result<ScheduleStatus, String> {
    set_auto_cleanup_schedule(enable, &frequency)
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
fn scan_large_files(path: String, min_mb: u64) -> Result<Vec<LargeFileEntry>, String> {
    find_large_files(&path, min_mb)
}

#[tauri::command]
fn scan_duplicate_files(path: String, min_kb: u64) -> Result<Vec<DuplicateGroup>, String> {
    find_duplicate_files(&path, min_kb)
}

#[tauri::command]
fn get_downloads_analysis() -> Result<DownloadsReport, String> {
    analyze_downloads()
}

#[tauri::command]
fn get_storage_sense() -> bool {
    get_storage_sense_enabled()
}

#[tauri::command]
fn toggle_storage_sense(enable: bool) -> Result<bool, String> {
    set_storage_sense_enabled(enable)
}

#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    reveal_in_explorer(&path)
}

#[tauri::command]
fn delete_single_file(path: String) -> Result<String, String> {
    delete_file_confirmed(&path)
}

#[tauri::command]
fn get_installed_apps() -> Vec<InstalledApp> {
    list_installed_apps()
}

#[tauri::command]
fn uninstall_app(uninstall_string: String) -> Result<String, String> {
    launch_uninstaller(&uninstall_string)
}

#[tauri::command]
fn find_app_leftovers(app_name: String, publisher: String) -> Vec<LeftoverEntry> {
    scan_app_leftovers(&app_name, &publisher)
}

#[tauri::command]
fn remove_leftover(path: String) -> Result<String, String> {
    delete_leftover_folder(&path)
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
fn get_security_overview() -> SecurityStatus {
    get_security_status()
}

#[tauri::command]
fn defender_action(action: String) -> Result<String, String> {
    run_defender_action(&action)
}

#[tauri::command]
fn network_diagnostics() -> Vec<NetworkDiagResult> {
    run_network_diagnostics()
}

#[tauri::command]
fn repair_action(action: String, state: State<'_, AppState>) -> Result<String, String> {
    run_repair_action(&action, state.is_admin)
}

#[tauri::command]
fn get_restore_points() -> Vec<RestorePointInfo> {
    list_restore_points()
}

#[tauri::command]
fn make_restore_point(description: String, state: State<'_, AppState>) -> Result<String, String> {
    create_restore_point(&description, state.is_admin)
}

#[tauri::command]
fn open_windows_tool(tool: String) -> Result<String, String> {
    launch_windows_tool(&tool)
}

#[tauri::command]
fn ocr_from_clipboard() -> Result<String, String> {
    run_offline_ocr_clipboard()
}

#[tauri::command]
fn save_text_report(prefix: String, content: String) -> Result<String, String> {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(std::env::temp_dir);
    let safe_prefix: String = prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let filename = format!(
        "VoltCare-{}_{}.txt",
        if safe_prefix.is_empty() {
            "Report"
        } else {
            &safe_prefix
        },
        Local::now().format("%Y-%m-%d_%H-%M-%S")
    );
    let path = dir.join(filename);
    std::fs::write(&path, content).map_err(|e| format!("Failed to save report: {e}"))?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
fn set_mini_mode(mini: bool, app: tauri::AppHandle) -> Result<(), String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "Main window unavailable".to_string())?;
    if mini {
        win.set_always_on_top(true).map_err(|e| e.to_string())?;
        win.set_size(Size::Logical(LogicalSize {
            width: 390.0,
            height: 98.0,
        }))
        .map_err(|e| e.to_string())?;
    } else {
        win.set_always_on_top(false).map_err(|e| e.to_string())?;
        win.set_size(Size::Logical(LogicalSize {
            width: 440.0,
            height: 720.0,
        }))
        .map_err(|e| e.to_string())?;
        let _ = win.center();
    }
    Ok(())
}

#[tauri::command]
fn exit_app(app: tauri::AppHandle) {
    app.exit(0);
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
    let networks =
        Networks::new_with_refreshed_list().expect("failed to initialize network monitor");
    let admin = is_elevated();

    tauri::Builder::default()
        .manage(AppState {
            sys: Mutex::new(sys),
            networks: Mutex::new(networks),
            last_tick: Mutex::new(Instant::now()),
            is_admin: admin,
        })
        .setup(|app| {
            let open_item = MenuItem::with_id(app, "open", "Open VoltCare", true, None::<&str>)?;
            let boost_item =
                MenuItem::with_id(app, "boost", "Quick Boost RAM", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Exit VoltCare", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &boost_item, &sep, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("voltcare-tray")
                .menu(&menu)
                .tooltip("VoltCare — Offline PC Manager (Right-click to Exit)")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                    "boost" => {
                        let state: State<'_, AppState> = app.state();
                        let mut sys = state.sys.lock().unwrap_or_else(|e| e.into_inner());
                        let _ = apply_ram_boost(&mut sys);
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("main") {
                            if win.is_visible().unwrap_or(false) {
                                let _ = win.hide();
                            } else {
                                let _ = win.show();
                                let _ = win.unminimize();
                                let _ = win.set_focus();
                            }
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard,
            run_junk_scan,
            run_junk_clean,
            get_custom_rules,
            update_custom_rules,
            boost_memory,
            execute_health_check,
            get_cleanup_schedule,
            set_cleanup_schedule,
            get_quick_paths,
            scan_disk_path,
            scan_large_files,
            scan_duplicate_files,
            get_downloads_analysis,
            get_storage_sense,
            toggle_storage_sense,
            reveal_path,
            delete_single_file,
            get_installed_apps,
            uninstall_app,
            find_app_leftovers,
            remove_leftover,
            get_startup_entries,
            set_startup_entry,
            get_processes,
            terminate_process,
            get_security_overview,
            defender_action,
            network_diagnostics,
            repair_action,
            get_restore_points,
            make_restore_point,
            open_windows_tool,
            ocr_from_clipboard,
            save_text_report,
            set_mini_mode,
            exit_app,
            open_external_url,
            relaunch_as_admin,
        ])
        .run(tauri::generate_context!())
        .expect("error while running VoltCare");
}
