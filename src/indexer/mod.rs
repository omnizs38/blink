//! Discovery of launchable applications, and launching them.

use std::path::PathBuf;

use anyhow::{Context as _, Result};

// Parsed on Linux; the module stays compiled everywhere so its tests run on every CI host.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod desktop;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
use windows as platform;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    /// The file to open (executable, `.lnk`, `.desktop` or `.app`).
    pub path: PathBuf,
    /// Command line from a `.desktop` file; `None` for files that are launched by path.
    pub exec: Option<String>,
}

impl AppEntry {
    /// Stable identifier used for frecency tracking.
    pub fn id(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }

    pub fn launch(&self) -> Result<()> {
        #[cfg(target_os = "linux")]
        if let Some(exec) = &self.exec {
            return desktop::spawn(exec);
        }
        open::that_detached(&self.path).with_context(|| format!("open {}", self.path.display()))
    }
}

/// Scans the OS application locations plus any user-configured paths.
///
/// Never fails: unreadable directories are skipped, because a launcher that
/// cannot start is worse than one that is missing an entry.
pub fn discover(extra: &[PathBuf]) -> Vec<AppEntry> {
    platform::discover(extra)
}

const DOCUMENT_EXTENSIONS: [&str; 24] = [
    "pdf", "doc", "docx", "txt", "md", "rtf", "pages", "numbers", "key", "xls", "xlsx", "ppt",
    "pptx", "csv", "png", "jpg", "jpeg", "gif", "heic", "webp", "svg", "mov", "mp4", "html",
];

/// Files in the user's Documents, Downloads and Desktop folders, two levels deep.
pub fn documents() -> Vec<AppEntry> {
    let Some(dirs) = directories::UserDirs::new() else {
        return Vec::new();
    };
    [dirs.document_dir(), dirs.download_dir(), dirs.desktop_dir()]
        .into_iter()
        .flatten()
        .flat_map(|dir| {
            walkdir::WalkDir::new(dir)
                .max_depth(2)
                .into_iter()
                .flatten()
        })
        .filter(|entry| entry.file_type().is_file() && is_document(entry.path()))
        .map(|entry| AppEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            path: entry.into_path(),
            exec: None,
        })
        .collect()
}

fn is_document(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            DOCUMENT_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(ext))
        })
}

/// Alphabetical, one entry per name.
pub(crate) fn finish(mut entries: Vec<AppEntry>) -> Vec<AppEntry> {
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    entries.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str) -> AppEntry {
        AppEntry {
            name: name.into(),
            path: name.into(),
            exec: None,
        }
    }

    #[test]
    fn only_document_extensions_are_indexed() {
        assert!(is_document(std::path::Path::new("Statement.PDF")));
        assert!(is_document(std::path::Path::new("notes.md")));
        assert!(!is_document(std::path::Path::new("Tool.exe")));
        assert!(!is_document(std::path::Path::new("no_extension")));
    }

    #[test]
    fn finish_sorts_and_dedupes_by_name() {
        let entries = finish(vec![entry("Zed"), entry("code"), entry("Code")]);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "code");
        assert_eq!(entries[1].name, "Zed");
    }
}
