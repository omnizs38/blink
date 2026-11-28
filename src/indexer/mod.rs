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
    fn finish_sorts_and_dedupes_by_name() {
        let entries = finish(vec![entry("Zed"), entry("code"), entry("Code")]);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "code");
        assert_eq!(entries[1].name, "Zed");
    }
}
