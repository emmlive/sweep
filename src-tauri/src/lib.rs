mod files;
mod junk;
mod startup;
mod util;

use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, State};
use util::{Allowlist, CleanResult};

/// Runs slow filesystem work off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct DiskInfo {
    total: u64,
    available: u64,
    platform: String,
    home: String,
    default_roots: Vec<String>,
    default_dupe_roots: Vec<String>,
}

#[tauri::command]
fn disk_info() -> DiskInfo {
    let home = dirs::home_dir().unwrap_or_default();
    let disks = sysinfo::Disks::new_with_refreshed_list();
    // The disk holding the home folder = the longest mount point that contains it.
    let disk = disks
        .list()
        .iter()
        .filter(|d| home.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len());
    DiskInfo {
        total: disk.map(|d| d.total_space()).unwrap_or(0),
        available: disk.map(|d| d.available_space()).unwrap_or(0),
        platform: std::env::consts::OS.into(),
        home: home.display().to_string(),
        default_roots: files::default_roots(),
        default_dupe_roots: files::default_dupe_roots(),
    }
}

#[tauri::command]
async fn scan_junk(app: AppHandle) -> Result<Vec<junk::JunkCategory>, String> {
    blocking(move || junk::scan(&app)).await
}

#[tauri::command]
async fn clean_junk(app: AppHandle, ids: Vec<String>) -> Result<CleanResult, String> {
    blocking(move || junk::clean(&app, &ids)).await
}

#[tauri::command]
async fn scan_large(app: AppHandle, allow: State<'_, Allowlist>, roots: Vec<String>, min_mb: u64, min_age_days: u64) -> Result<Vec<files::FileInfo>, String> {
    let allow = allow.inner().clone();
    blocking(move || files::find_large(&app, &allow, roots, min_mb, min_age_days)).await
}

#[tauri::command]
async fn scan_duplicates(app: AppHandle, allow: State<'_, Allowlist>, roots: Vec<String>, min_kb: u64) -> Result<Vec<files::DupeGroup>, String> {
    let allow = allow.inner().clone();
    blocking(move || files::find_duplicates(&app, &allow, roots, min_kb)).await
}

#[tauri::command]
async fn trash_files(allow: State<'_, Allowlist>, paths: Vec<String>) -> Result<CleanResult, String> {
    let allow = allow.inner().clone();
    blocking(move || files::trash_files(&allow, paths)).await
}

#[tauri::command]
async fn list_startup() -> Result<Vec<startup::StartupItem>, String> {
    blocking(startup::list).await
}

#[tauri::command]
async fn set_startup_enabled(id: String, enabled: bool) -> Result<(), String> {
    blocking(move || startup::set_enabled(&id, enabled)).await?
}

#[tauri::command]
fn open_startup_settings() -> Result<(), String> {
    startup::open_settings()
}

#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    util::reveal(&PathBuf::from(path))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Allowlist::default())
        .invoke_handler(tauri::generate_handler![
            disk_info,
            scan_junk,
            clean_junk,
            scan_large,
            scan_duplicates,
            trash_files,
            list_startup,
            set_startup_enabled,
            open_startup_settings,
            reveal
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sweep");
}
