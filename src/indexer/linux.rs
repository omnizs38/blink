//! Linux: XDG desktop entries (system, user, Flatpak and Snap exports).

use std::env;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use walkdir::WalkDir;

use super::{desktop, finish, AppEntry};

pub fn discover(extra: &[PathBuf]) -> Vec<AppEntry> {
    let mut roots = Vec::new();
    match env::var_os("XDG_DATA_HOME") {
        Some(home) => roots.push(PathBuf::from(home).join("applications")),
        None => {
            if let Some(home) = env::var_os("HOME") {
                roots.push(Path::new(&home).join(".local/share/applications"));
            }
        }
    }
    let data_dirs =
        env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    for dir in env::split_paths(&data_dirs) {
        roots.push(dir.join("applications"));
    }
    roots.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    if let Some(home) = env::var_os("HOME") {
        roots.push(Path::new(&home).join(".local/share/flatpak/exports/share/applications"));
    }
    roots.push(PathBuf::from("/var/lib/snapd/desktop/applications"));

    let mut entries: Vec<AppEntry> = roots.par_iter().flat_map(|dir| scan(dir)).collect();
    for path in extra {
        if path.is_dir() {
            entries.extend(scan_recursive(path));
        } else if let Some(entry) = parse_file(path) {
            entries.push(entry);
        }
    }

    finish(entries)
}

fn scan(dir: &Path) -> Vec<AppEntry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
        .filter_map(|path| parse_file(&path))
        .collect()
}

fn scan_recursive(dir: &Path) -> Vec<AppEntry> {
    WalkDir::new(dir)
        .max_depth(3)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "desktop"))
        .filter_map(|entry| parse_file(entry.path()))
        .collect()
}

fn parse_file(path: &Path) -> Option<AppEntry> {
    let text = std::fs::read_to_string(path).ok()?;
    let parsed = desktop::parse(&text)?;
    Some(AppEntry {
        name: parsed.name,
        path: path.to_path_buf(),
        exec: Some(parsed.exec),
    })
}
