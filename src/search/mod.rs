use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use tracing::warn;

use crate::action::Action;
use crate::config::Frecency;
use crate::indexer::{self, AppEntry};

pub const MAX_RESULTS: usize = 60;
/// Points added to the fuzzy score for a maximally frequent and recent entry.
const FRECENCY_WEIGHT: f64 = 40.0;

#[derive(Clone, Debug)]
pub struct Hit {
    pub title: String,
    pub detail: String,
    pub score: f64,
    pub action: Action,
}

/// Ranks applications against `query`. An empty query lists the most used entries first.
pub fn rank(entries: &[AppEntry], query: &str, frecency: &Frecency, now: u64) -> Vec<Hit> {
    let query = query.trim();
    if query.is_empty() {
        let mut hits: Vec<Hit> = entries
            .iter()
            .map(|entry| hit(entry.clone(), 0, frecency, now))
            .collect();
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        hits.truncate(MAX_RESULTS);
        return hits;
    }

    let matcher = SkimMatcherV2::default().smart_case();
    let mut hits: Vec<Hit> = entries
        .iter()
        .filter_map(|entry| {
            let score = matcher.fuzzy_match(&entry.name, query)?;
            Some(hit(entry.clone(), score, frecency, now))
        })
        .collect();
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    hits.truncate(MAX_RESULTS);
    hits
}

fn hit(entry: AppEntry, fuzzy: i64, frecency: &Frecency, now: u64) -> Hit {
    let bonus = frecency.score(&entry.id(), now) * FRECENCY_WEIGHT;
    Hit {
        title: entry.name.clone(),
        detail: entry.path.display().to_string(),
        score: fuzzy as f64 + bonus,
        action: Action::App(entry),
    }
}

impl Hit {
    /// Stable identity for the native list and its selection.
    pub fn key(&self) -> String {
        match &self.action {
            Action::App(entry) => format!("app:{}", entry.id()),
            Action::Copy(text) => format!("copy:{text}"),
            Action::OpenUrl(url) => format!("url:{url}"),
            Action::System(command) => format!("system:{command:?}"),
        }
    }
}

/// Owns the background thread that scans the OS for applications.
pub struct Index {
    updates: Receiver<Vec<AppEntry>>,
    reload: Sender<()>,
    loading: bool,
}

impl Index {
    pub fn new(extra: Vec<PathBuf>) -> Self {
        let (reload, reload_rx) = mpsc::channel::<()>();
        let (updates, updates_rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("indexer".into())
            .spawn(move || loop {
                let mut entries = indexer::discover(&extra);
                entries.extend(indexer::documents());
                tracing::info!(count = entries.len(), "application index refreshed");
                if updates.send(entries).is_err() {
                    break;
                }
                if reload_rx.recv().is_err() {
                    break;
                }
            });
        if let Err(err) = spawned {
            warn!("cannot start indexer thread: {err}");
        }
        Self {
            updates: updates_rx,
            reload,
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

    pub fn reload(&self) {
        // A closed channel means the indexer thread is gone; the next poll reports it.
        let _ = self.reload.send(());
    }

    pub fn loading(&self) -> bool {
        self.loading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    fn entry(name: &str) -> AppEntry {
        AppEntry {
            name: name.into(),
            path: name.into(),
            exec: None,
        }
    }

    fn entry_at(name: &str, path: &str) -> AppEntry {
        AppEntry {
            name: name.into(),
            path: path.into(),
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
        let hits = rank(&entries, "chr", &Frecency::default(), NOW);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Google Chrome");
    }

    #[test]
    fn exact_prefix_outranks_scattered_match() {
        let entries = [entry("Arc"), entry("Advanced Combat Environment")];
        let hits = rank(&entries, "arc", &Frecency::default(), NOW);
        assert_eq!(hits[0].title, "Arc");
    }

    #[test]
    fn empty_query_keeps_index_order_without_usage() {
        let entries = [entry("Bravo"), entry("Alpha")];
        let hits = rank(&entries, "   ", &Frecency::default(), NOW);
        assert_eq!(hits[0].title, "Alpha");
        assert_eq!(hits.len(), 2);
    }

    #[test]
    fn frecency_breaks_fuzzy_ties() {
        let entries = [entry_at("Tool", "a"), entry_at("Tool", "b")];
        let mut frecency = Frecency::default();
        frecency.record("b", NOW);
        frecency.record("b", NOW);
        let hits = rank(&entries, "tool", &frecency, NOW);
        assert_eq!(hits[0].detail, "b");
    }

    #[test]
    fn frecency_orders_the_empty_query() {
        let entries = [entry("Bravo"), entry("Alpha")];
        let mut frecency = Frecency::default();
        frecency.record("Bravo", NOW);
        let hits = rank(&entries, "", &frecency, NOW);
        assert_eq!(hits[0].title, "Bravo");
    }

    #[test]
    fn no_match_returns_nothing() {
        let entries = [entry("Firefox")];
        assert!(rank(&entries, "zzz", &Frecency::default(), NOW).is_empty());
    }
}
