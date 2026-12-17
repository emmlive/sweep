//! Temp and cache files. The backend decides which folders count as junk; the UI
//! only sends back category ids, never paths.

use crate::util::{self, CleanResult};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Runtime};

/// Temp folders: only items untouched for a day are cleaned, so running apps
/// don't lose files they're using right now.
const TEMP_MIN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

struct Category {
    id: &'static str,
    label: &'static str,
    group: &'static str,
    hint: &'static str,
    /// Folders whose *contents* get cleaned (the folders themselves stay).
    roots: Vec<PathBuf>,
    /// Child names to leave alone inside the roots.
    exclude: Vec<String>,
    min_age: Option<Duration>,
}

#[derive(Serialize)]
pub struct JunkCategory {
    pub id: String,
    pub label: String,
    pub group: String,
    pub hint: String,
    pub paths: Vec<String>,
    pub size: u64,
    pub files: u64,
}

/// Every child of `root` that this category would clean.
fn targets(cat: &Category) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in &cat.roots {
        let Ok(rd) = std::fs::read_dir(root) else { continue };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if cat.exclude.iter().any(|x| name == *x || (x.ends_with('*') && name.starts_with(&x[..x.len() - 1]))) {
                continue;
            }
            if let Some(age) = cat.min_age {
                match entry.metadata() {
                    Ok(m) if util::older_than(&m, age) => {}
                    _ => continue,
                }
            }
            out.push(entry.path());
        }
    }
    out
}

/// Chromium browsers keep caches per profile: Default, Profile 1, Profile 2...
#[cfg(windows)]
fn chromium_caches(user_data: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(user_data) else { return out };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n == "Default" || n.starts_with("Profile ") {
            for sub in ["Cache", "Code Cache", "GPUCache"] {
                let p = e.path().join(sub);
                if p.is_dir() {
                    out.push(p);
                }
            }
        }
    }
    out
}

#[allow(dead_code)]
fn subdirs(parent: &Path, child: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(parent) {
        for e in rd.flatten() {
            let p = e.path().join(child);
            if p.is_dir() {
                out.push(p);
            }
        }
    }
    out
}

#[cfg(windows)]
fn categories() -> Vec<Category> {
    let local = dirs::data_local_dir().unwrap_or_default(); // %LOCALAPPDATA%
    let windir = std::env::var("WINDIR").map(PathBuf::from).unwrap_or_else(|_| "C:\\Windows".into());
    vec![
        Category { id: "user_temp", label: "Temporary files", group: "System", hint: "Your temp folder (items older than 24 hours)",
            roots: vec![std::env::temp_dir()], exclude: vec![], min_age: Some(TEMP_MIN_AGE) },
        Category { id: "windows_temp", label: "Windows temp files", group: "System", hint: "Needs admin rights for some files",
            roots: vec![windir.join("Temp")], exclude: vec![], min_age: Some(TEMP_MIN_AGE) },
        Category { id: "crash_dumps", label: "Crash dumps", group: "System", hint: "Memory dumps left by crashed apps",
            roots: vec![local.join("CrashDumps")], exclude: vec![], min_age: None },
        Category { id: "error_reports", label: "Error reports", group: "System", hint: "Windows Error Reporting archives",
            roots: vec![local.join("Microsoft\\Windows\\WER\\ReportArchive"), local.join("Microsoft\\Windows\\WER\\ReportQueue")],
            exclude: vec![], min_age: None },
        Category { id: "inet_cache", label: "Internet cache", group: "System", hint: "Cache used by Windows and older apps",
            roots: vec![local.join("Microsoft\\Windows\\INetCache")], exclude: vec![], min_age: None },
        Category { id: "chrome", label: "Google Chrome cache", group: "Browsers", hint: "Close Chrome first for best results",
            roots: chromium_caches(&local.join("Google\\Chrome\\User Data")), exclude: vec![], min_age: None },
        Category { id: "edge", label: "Microsoft Edge cache", group: "Browsers", hint: "Close Edge first for best results",
            roots: chromium_caches(&local.join("Microsoft\\Edge\\User Data")), exclude: vec![], min_age: None },
        Category { id: "brave", label: "Brave cache", group: "Browsers", hint: "Close Brave first for best results",
            roots: chromium_caches(&local.join("BraveSoftware\\Brave-Browser\\User Data")), exclude: vec![], min_age: None },
        Category { id: "firefox", label: "Firefox cache", group: "Browsers", hint: "Close Firefox first for best results",
            roots: subdirs(&local.join("Mozilla\\Firefox\\Profiles"), "cache2"), exclude: vec![], min_age: None },
    ]
}

#[cfg(target_os = "macos")]
fn categories() -> Vec<Category> {
    let home = dirs::home_dir().unwrap_or_default();
    let caches = home.join("Library/Caches");
    vec![
        Category { id: "user_temp", label: "Temporary files", group: "System", hint: "Your temp folder (items older than 24 hours)",
            roots: vec![std::env::temp_dir()], exclude: vec![], min_age: Some(TEMP_MIN_AGE) },
        Category { id: "app_caches", label: "App caches", group: "System", hint: "~/Library/Caches (Apple system caches are left alone)",
            roots: vec![caches.clone()],
            exclude: vec!["com.apple.*".into(), "Google".into(), "Microsoft Edge".into(), "BraveSoftware".into(), "Firefox".into()],
            min_age: None },
        Category { id: "logs", label: "App logs", group: "System", hint: "~/Library/Logs",
            roots: vec![home.join("Library/Logs")], exclude: vec![], min_age: None },
        Category { id: "xcode", label: "Xcode DerivedData", group: "Developer", hint: "Build cache; Xcode rebuilds it when needed",
            roots: vec![home.join("Library/Developer/Xcode/DerivedData")], exclude: vec![], min_age: None },
        Category { id: "chrome", label: "Google Chrome cache", group: "Browsers", hint: "Close Chrome first for best results",
            roots: vec![caches.join("Google/Chrome")], exclude: vec![], min_age: None },
        Category { id: "edge", label: "Microsoft Edge cache", group: "Browsers", hint: "Close Edge first for best results",
            roots: vec![caches.join("Microsoft Edge")], exclude: vec![], min_age: None },
        Category { id: "brave", label: "Brave cache", group: "Browsers", hint: "Close Brave first for best results",
            roots: vec![caches.join("BraveSoftware/Brave-Browser")], exclude: vec![], min_age: None },
        Category { id: "firefox", label: "Firefox cache", group: "Browsers", hint: "Close Firefox first for best results",
            roots: subdirs(&caches.join("Firefox/Profiles"), "cache2"), exclude: vec![], min_age: None },
    ]
}

/// Linux isn't a target, but this keeps the project compiling (and testable) there.
#[cfg(not(any(windows, target_os = "macos")))]
fn categories() -> Vec<Category> {
    let home = dirs::home_dir().unwrap_or_default();
    vec![
        Category { id: "user_temp", label: "Temporary files", group: "System", hint: "Items older than 24 hours",
            roots: vec![std::env::temp_dir()], exclude: vec![], min_age: Some(TEMP_MIN_AGE) },
        Category { id: "app_caches", label: "App caches", group: "System", hint: "~/.cache",
            roots: vec![home.join(".cache")], exclude: vec![], min_age: None },
    ]
}

pub fn scan<R: Runtime>(app: &AppHandle<R>) -> Vec<JunkCategory> {
    let mut out = Vec::new();
    let mut counted = 0u64;
    for cat in categories() {
        let mut size = 0;
        let mut files = 0;
        for t in targets(&cat) {
            let (s, f) = util::tree_size(&t);
            size += s;
            files += f;
            counted += 1;
            util::progress(app, "Checking temp and cache folders", counted, 25, &t);
        }
        if size > 0 {
            out.push(JunkCategory {
                id: cat.id.into(),
                label: cat.label.into(),
                group: cat.group.into(),
                hint: cat.hint.into(),
                paths: cat.roots.iter().map(|p| p.display().to_string()).collect(),
                size,
                files,
            });
        }
    }
    out.sort_by(|a, b| b.size.cmp(&a.size));
    out
}

pub fn clean<R: Runtime>(app: &AppHandle<R>, ids: &[String]) -> CleanResult {
    let mut res = CleanResult::default();
    for cat in categories().into_iter().filter(|c| ids.iter().any(|i| i == c.id)) {
        let mut skipped = 0u64;
        for t in targets(&cat) {
            let (size, _) = util::tree_size(&t);
            util::progress(app, "Moving to Trash", res.trashed + 1, 10, &t);
            match util::move_to_trash(&t) {
                Ok(()) => {
                    res.trashed += 1;
                    res.freed += size;
                }
                // Files in use or protected by the OS are expected; just count them.
                Err(_) => skipped += 1,
            }
        }
        if skipped > 0 {
            res.failed.push(format!("{}: {} item(s) in use or protected, skipped", cat.label, skipped));
        }
    }
    res
}
