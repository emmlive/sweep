//! Shared helpers: walking folders safely, progress events, moving things to the Trash.

use serde::Serialize;
use std::collections::HashSet;
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Runtime};

/// Paths the UI is allowed to send back for deletion. Only files that a scan in
/// this session actually surfaced can be trashed, so the frontend can never ask
/// the backend to delete an arbitrary path.
#[derive(Default, Clone)]
pub struct Allowlist(pub Arc<Mutex<HashSet<PathBuf>>>);

impl Allowlist {
    pub fn add_all<I: IntoIterator<Item = PathBuf>>(&self, paths: I) {
        let mut set = self.0.lock().unwrap();
        set.extend(paths);
    }
    pub fn contains(&self, p: &Path) -> bool {
        self.0.lock().unwrap().contains(p)
    }
    pub fn remove(&self, p: &Path) {
        self.0.lock().unwrap().remove(p);
    }
}

#[derive(Serialize, Clone)]
pub struct Progress {
    pub phase: String,
    pub count: u64,
    pub detail: String,
}

/// Sends a progress event to the UI, throttled to every `every` items.
pub fn progress<R: Runtime>(app: &AppHandle<R>, phase: &str, count: u64, every: u64, detail: &Path) {
    if count % every == 0 {
        let _ = app.emit(
            "scan-progress",
            Progress {
                phase: phase.into(),
                count,
                detail: detail.display().to_string(),
            },
        );
    }
}

/// Folder names we never descend into when scanning for large or duplicate files.
/// These hold app data, system files or build output that users shouldn't hand-delete.
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "Library",              // macOS app data
    "AppData",              // Windows app data
    "Applications",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "Windows",
    "$Recycle.Bin",
    "System Volume Information",
    "System",
    "private",
    "target",               // Rust build output
    "venv",
    "__pycache__",
];

/// True for folder entries a user-file scan should skip entirely.
pub fn skip_dir(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 {
        return false;
    }
    let name = entry.file_name().to_string_lossy();
    entry.file_type().is_dir() && (name.starts_with('.') || SKIP_DIRS.contains(&name.as_ref()))
}

/// True if this file is a cloud placeholder (OneDrive "online-only", iCloud evicted).
/// Reading such a file would force a download, so scans leave them alone.
#[cfg(windows)]
pub fn is_cloud_placeholder(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
    const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x40000;
    const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x400000;
    meta.file_attributes() & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(target_os = "macos")]
pub fn is_cloud_placeholder(meta: &Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const SF_DATALESS: u32 = 0x4000_0000;
    meta.st_flags() & SF_DATALESS != 0
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn is_cloud_placeholder(_meta: &Metadata) -> bool {
    false
}

pub fn unix_secs(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn older_than(meta: &Metadata, age: Duration) -> bool {
    match meta.modified() {
        Ok(m) => SystemTime::now().duration_since(m).map(|d| d >= age).unwrap_or(false),
        Err(_) => true,
    }
}

/// Total size and file count under a path (does not follow symlinks).
pub fn tree_size(path: &Path) -> (u64, u64) {
    let mut size = 0;
    let mut files = 0;
    for e in walkdir::WalkDir::new(path).follow_links(false).into_iter().flatten() {
        if e.file_type().is_file() {
            if let Ok(m) = e.metadata() {
                size += m.len();
                files += 1;
            }
        }
    }
    (size, files)
}

/// Moves a file or folder to the Trash (macOS) or Recycle Bin (Windows).
#[cfg(target_os = "macos")]
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    use trash::macos::{DeleteMethod, TrashContextExtMacos};
    // NSFileManager is fast and doesn't trigger the "control Finder" permission prompt.
    let mut ctx = trash::TrashContext::default();
    ctx.set_delete_method(DeleteMethod::NsFileManager);
    ctx.delete(path).map_err(|e| e.to_string())
}

#[cfg(not(target_os = "macos"))]
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| e.to_string())
}

#[derive(Serialize, Default)]
pub struct CleanResult {
    pub trashed: u64,
    pub freed: u64,
    pub failed: Vec<String>,
}

/// Opens the system file browser with this item selected.
pub fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg("-R").arg(path).spawn();
    #[cfg(windows)]
    let r = {
        use std::os::windows::process::CommandExt;
        // explorer needs /select,"path" exactly; normal arg quoting breaks it.
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn()
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}
