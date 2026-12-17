//! Large/old files and duplicate files in the user's own folders.

use crate::util::{self, Allowlist};
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Runtime};
use walkdir::WalkDir;

#[derive(Serialize, Clone)]
pub struct FileInfo {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

/// Visits every regular, locally stored file under the roots, skipping app-data
/// and hidden folders, symlinks and cloud placeholders.
fn walk_files<R: Runtime>(app: &AppHandle<R>, roots: &[PathBuf], phase: &str, mut f: impl FnMut(PathBuf, &std::fs::Metadata)) {
    let mut n = 0u64;
    for root in roots {
        let walker = WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| !util::skip_dir(e));
        for entry in walker.flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if util::is_cloud_placeholder(&meta) {
                continue;
            }
            n += 1;
            util::progress(app, phase, n, 500, entry.path());
            f(entry.into_path(), &meta);
        }
    }
}

fn info(path: &Path, meta: &std::fs::Metadata) -> FileInfo {
    FileInfo {
        path: path.display().to_string(),
        name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        size: meta.len(),
        modified: meta.modified().map(util::unix_secs).unwrap_or(0),
    }
}

/// Default folders: the whole home folder for large files.
pub fn default_roots() -> Vec<String> {
    dirs::home_dir().into_iter().map(|p| p.display().to_string()).collect()
}

/// Default folders for duplicates: where people actually keep their own files.
pub fn default_dupe_roots() -> Vec<String> {
    [dirs::download_dir(), dirs::document_dir(), dirs::desktop_dir(), dirs::picture_dir(), dirs::video_dir(), dirs::audio_dir()]
        .into_iter()
        .flatten()
        .filter(|p| p.is_dir())
        .map(|p| p.display().to_string())
        .collect()
}

const MAX_LARGE_RESULTS: usize = 500;

pub fn find_large<R: Runtime>(app: &AppHandle<R>, allow: &Allowlist, roots: Vec<String>, min_mb: u64, min_age_days: u64) -> Vec<FileInfo> {
    let roots: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).collect();
    let min_size = min_mb.saturating_mul(1024 * 1024);
    let min_age = Duration::from_secs(min_age_days * 86_400);
    let mut hits: Vec<(PathBuf, FileInfo)> = Vec::new();

    walk_files(app, &roots, "Looking for large files", |path, meta| {
        if meta.len() >= min_size && (min_age_days == 0 || util::older_than(meta, min_age)) {
            let i = info(&path, meta);
            hits.push((path, i));
        }
    });

    hits.sort_by(|a, b| b.1.size.cmp(&a.1.size));
    hits.truncate(MAX_LARGE_RESULTS);
    allow.add_all(hits.iter().map(|(p, _)| p.clone()));
    hits.into_iter().map(|(_, i)| i).collect()
}

#[derive(Serialize)]
pub struct DupeGroup {
    pub size: u64,
    /// Oldest copy first, so it's the natural one to keep.
    pub files: Vec<FileInfo>,
}

/// Hash of the first 64 KB: a cheap filter before reading whole files.
fn head_hash(path: &Path) -> Option<blake3::Hash> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut f = File::open(path).ok()?;
    let mut filled = 0;
    while filled < buf.len() {
        match f.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => return None,
        }
    }
    Some(blake3::hash(&buf[..filled]))
}

fn full_hash(path: &Path) -> Option<blake3::Hash> {
    let mut h = blake3::Hasher::new();
    h.update_reader(File::open(path).ok()?).ok()?;
    Some(h.finalize())
}

/// Groups entries by a key, keeping only groups that still have 2+ members.
fn regroup<K: std::hash::Hash + Eq>(items: Vec<(PathBuf, FileInfo)>, key: impl Fn(&Path) -> Option<K>) -> Vec<Vec<(PathBuf, FileInfo)>> {
    let mut map: HashMap<K, Vec<(PathBuf, FileInfo)>> = HashMap::new();
    for it in items {
        if let Some(k) = key(&it.0) {
            map.entry(k).or_default().push(it);
        }
    }
    map.into_values().filter(|g| g.len() > 1).collect()
}

pub fn find_duplicates<R: Runtime>(app: &AppHandle<R>, allow: &Allowlist, roots: Vec<String>, min_kb: u64) -> Vec<DupeGroup> {
    let roots: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).collect();
    let min_size = min_kb.max(1).saturating_mul(1024);

    // 1. Group by exact size. Hard links to the same file aren't real duplicates.
    let mut by_size: HashMap<u64, Vec<(PathBuf, FileInfo)>> = HashMap::new();
    #[cfg(unix)]
    let mut seen_inodes = std::collections::HashSet::new();
    walk_files(app, &roots, "Indexing files", |path, meta| {
        if meta.len() < min_size {
            return;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if !seen_inodes.insert((meta.dev(), meta.ino())) {
                return;
            }
        }
        let i = info(&path, meta);
        by_size.entry(meta.len()).or_default().push((path, i));
    });

    // 2. Same size → compare the first 64 KB, then 3. the full contents.
    let mut groups = Vec::new();
    let mut checked = 0u64;
    for (_, same_size) in by_size.into_iter().filter(|(_, v)| v.len() > 1) {
        checked += same_size.len() as u64;
        util::progress(app, "Comparing file contents", checked, 50, &same_size[0].0);
        for same_head in regroup(same_size, head_hash) {
            let small = same_head[0].1.size <= 64 * 1024; // head hash already covered it all
            let finals = if small { vec![same_head] } else { regroup(same_head, full_hash) };
            for mut g in finals {
                g.sort_by_key(|(_, i)| i.modified);
                groups.push(g);
            }
        }
    }

    // Biggest wasted space first.
    groups.sort_by_key(|g| std::cmp::Reverse(g[0].1.size * (g.len() as u64 - 1)));
    allow.add_all(groups.iter().flatten().map(|(p, _)| p.clone()));
    groups
        .into_iter()
        .map(|g| DupeGroup { size: g[0].1.size, files: g.into_iter().map(|(_, i)| i).collect() })
        .collect()
}

/// Trashes files the UI picked, but only ones a scan surfaced this session.
pub fn trash_files(allow: &Allowlist, paths: Vec<String>) -> util::CleanResult {
    let mut res = util::CleanResult::default();
    for p in paths {
        let path = PathBuf::from(&p);
        if !allow.contains(&path) {
            res.failed.push(format!("{p}: not from a scan, skipped"));
            continue;
        }
        let size = match std::fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_file() => m.len(),
            _ => {
                res.failed.push(format!("{p}: no longer exists"));
                allow.remove(&path);
                continue;
            }
        };
        match util::move_to_trash(&path) {
            Ok(()) => {
                res.trashed += 1;
                res.freed += size;
                allow.remove(&path);
            }
            Err(e) => res.failed.push(format!("{p}: {e}")),
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_duplicates_and_guards_trash() {
        let app = tauri::test::mock_app();
        let h = app.handle().clone();
        let dir = std::env::temp_dir().join(format!("sweep-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::create_dir_all(dir.join("node_modules")).unwrap();
        let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let mut big2 = big.clone();
        *big2.last_mut().unwrap() ^= 1; // same size + same head, different tail
        fs::write(dir.join("a.bin"), &big).unwrap();
        fs::write(dir.join("sub/a-copy.bin"), &big).unwrap();
        fs::write(dir.join("near-miss.bin"), &big2).unwrap();
        fs::write(dir.join("node_modules/a.bin"), &big).unwrap(); // skipped folder
        fs::write(dir.join("small1.txt"), b"hello").unwrap();
        fs::write(dir.join("small2.txt"), b"hello").unwrap(); // below min size

        let allow = Allowlist::default();
        let groups = find_duplicates(&h, &allow, vec![dir.display().to_string()], 1);
        assert_eq!(groups.len(), 1, "one real duplicate group");
        assert_eq!(groups[0].files.len(), 2);

        let large = find_large(&h, &allow, vec![dir.display().to_string()], 0, 0);
        assert_eq!(large.len(), 5, "node_modules skipped");

        // A path no scan returned must be refused.
        let outside = std::env::temp_dir().join("sweep-not-scanned.txt");
        fs::write(&outside, b"x").unwrap();
        let r = trash_files(&allow, vec![outside.display().to_string()]);
        assert_eq!(r.trashed, 0);
        assert!(outside.exists());
        fs::remove_file(&outside).unwrap();

        let _ = fs::remove_dir_all(&dir);
    }
}
