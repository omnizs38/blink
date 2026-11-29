//! macOS: `.app` bundles in the standard application folders.

use std::env;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use super::{finish, AppEntry};

pub fn discover(extra: &[PathBuf]) -> Vec<AppEntry> {
    let mut roots: Vec<PathBuf> = ["/Applications", "/System/Applications"]
        .iter()
        .map(PathBuf::from)
        .collect();
    if let Some(home) = env::var_os("HOME") {
        roots.push(Path::new(&home).join("Applications"));
    }

    let mut entries: Vec<AppEntry> = roots.par_iter().flat_map(|dir| scan(dir, 2)).collect();
    for path in extra {
        if path.is_dir() {
            entries.extend(scan(path, 3));
        } else if let Some(entry) = entry_for(path) {
            entries.push(entry);
        }
    }

    finish(entries)
}

fn scan(dir: &Path, depth: usize) -> Vec<AppEntry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for entry in read.filter_map(Result::ok) {
        let path = entry.path();
        if let Some(app) = entry_for(&path) {
            entries.push(app);
        } else if depth > 1 && path.is_dir() {
            entries.extend(scan(&path, depth - 1));
        }
    }
    entries
}

fn entry_for(path: &Path) -> Option<AppEntry> {
    if path.extension().is_none_or(|ext| ext != "app") {
        return None;
    }
    let name = path.file_stem()?.to_string_lossy().into_owned();
    Some(AppEntry {
        name,
        path: path.to_path_buf(),
        exec: None,
    })
}
