//! Fuzzy ranking and the background application index.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use tracing::warn;

use crate::indexer::{self, AppEntry};

pub const MAX_RESULTS: usize = 60;

#[derive(Clone, Debug)]
pub struct Hit {
    pub entry: AppEntry,
    pub score: i64,
}

/// Ranks applications against `query`. An empty query lists everything alphabetically.
pub fn rank(entries: &[AppEntry], query: &str) -> Vec<Hit> {
    let query = query.trim();
    if query.is_empty() {
        return entries
            .iter()
            .take(MAX_RESULTS)
            .cloned()
            .map(|entry| Hit { entry, score: 0 })
            .collect();
    }

    let matcher = SkimMatcherV2::default().smart_case();
    let mut hits: Vec<Hit> = entries
        .iter()
        .filter_map(|entry| {
            let score = matcher.fuzzy_match(&entry.name, query)?;
            Some(Hit {
                entry: entry.clone(),
                score,
            })
        })
        .collect();
    hits.sort_by(|a, b| {
        b.score.cmp(&a.score).then_with(|| {
            a.entry
                .name
                .to_lowercase()
                .cmp(&b.entry.name.to_lowercase())
        })
    });
    hits.truncate(MAX_RESULTS);
    hits
}

/// Owns the background thread that scans the OS for applications.
pub struct Index {
    updates: Receiver<Vec<AppEntry>>,
    loading: bool,
}

impl Index {
    pub fn new(extra: Vec<PathBuf>) -> Self {
        let (updates, updates_rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("indexer".into())
            .spawn(move || {
                let entries = indexer::discover(&extra);
                tracing::info!(count = entries.len(), "application index refreshed");
                let _ = updates.send(entries);
            });
        if let Err(err) = spawned {
            warn!("cannot start indexer thread: {err}");
        }
        Self {
            updates: updates_rx,
            loading: true,
        }
    }

    /// Returns a finished index, if the background thread sent one.
    pub fn poll(&mut self) -> Option<Vec<AppEntry>> {
        match self.updates.try_recv() {
            Ok(entries) => {
                self.loading = false;
                Some(entries)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.loading = false;
                None
            }
        }
    }

    pub fn loading(&self) -> bool {
        self.loading
    }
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
    fn matches_subsequences() {
        let entries = [
            entry("Calculator"),
            entry("Google Chrome"),
            entry("Terminal"),
        ];
        let hits = rank(&entries, "chr");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entry.name, "Google Chrome");
    }

    #[test]
    fn exact_prefix_outranks_scattered_match() {
        let entries = [entry("Arc"), entry("Advanced Combat Environment")];
        let hits = rank(&entries, "arc");
        assert_eq!(hits[0].entry.name, "Arc");
    }

    #[test]
    fn empty_query_keeps_index_order() {
        let entries = [entry("Bravo"), entry("Alpha")];
        let hits = rank(&entries, "   ");
        assert_eq!(hits[0].entry.name, "Bravo");
        assert_eq!(hits.len(), 2);
    }

    #[test]
    fn no_match_returns_nothing() {
        let entries = [entry("Firefox")];
        assert!(rank(&entries, "zzz").is_empty());
    }
}
