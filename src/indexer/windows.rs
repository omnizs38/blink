//! Windows: Start Menu shortcuts, PATH executables and user-configured paths.

use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use walkdir::WalkDir;

use super::{finish, AppEntry};

pub fn discover(extra: &[PathBuf]) -> Vec<AppEntry> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();

    let mut roots = Vec::new();
    if let Some(dir) = env::var_os("APPDATA") {
        roots.push(Path::new(&dir).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(dir) = env::var_os("ProgramData") {
        roots.push(Path::new(&dir).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    let shortcuts: Vec<AppEntry> = roots
        .par_iter()
        .flat_map(|dir| scan_shortcuts(dir))
        .collect();
    push_unique(shortcuts, &mut entries, &mut seen);

    let path_dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    let binaries: Vec<AppEntry> = path_dirs
        .par_iter()
        .flat_map(|dir| scan_binaries(dir))
        .collect();
    push_unique(binaries, &mut entries, &mut seen);

    for path in extra {
        let found = if path.is_dir() {
            scan_shortcuts(path)
        } else {
            entry_for(path).into_iter().collect()
        };
        push_unique(found, &mut entries, &mut seen);
    }

    finish(entries)
}

fn push_unique(found: Vec<AppEntry>, out: &mut Vec<AppEntry>, seen: &mut HashSet<String>) {
    for entry in found {
        if seen.insert(entry.path.to_string_lossy().to_lowercase()) {
            out.push(entry);
        }
    }
}

fn scan_shortcuts(dir: &Path) -> Vec<AppEntry> {
    WalkDir::new(dir)
        .max_depth(6)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| has_extension(entry.path(), "lnk"))
        .filter_map(|entry| entry_for(entry.path()))
        .collect()
}

fn scan_binaries(dir: &Path) -> Vec<AppEntry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.filter_map(Result::ok)
        .filter(|entry| has_extension(&entry.path(), "exe"))
        .filter_map(|entry| entry_for(&entry.path()))
        .collect()
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

fn entry_for(path: &Path) -> Option<AppEntry> {
    let name = path.file_stem()?.to_string_lossy().into_owned();
    (!name.is_empty()).then(|| AppEntry {
        name,
        path: path.to_path_buf(),
        exec: None,
    })
}
