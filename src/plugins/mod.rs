//! Inline query modules: calculator, web search and system commands.

pub mod calc;
pub mod system;
pub mod web;

use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;

use crate::action::Action;
use crate::search::Hit;

/// Hits that do not come from the application index. They are shown before app results.
pub fn hits(query: &str, engines: &web::Engines) -> Vec<Hit> {
    let mut hits = Vec::new();

    if let Some(value) = calc::evaluate(query) {
        let result = calc::format(value);
        hits.push(Hit {
            title: format!("= {result}"),
            detail: format!("{}  -  Enter copies the result", query.trim()),
            score: 0.0,
            action: Action::Copy(result),
        });
    }

    if let Some(command) = system::SystemCommand::parse(query) {
        hits.push(Hit {
            title: command.label().to_owned(),
            detail: "System command".to_owned(),
            score: 0.0,
            action: Action::System(command),
        });
    }

    if let Some(filter) = query.trim().strip_prefix('>') {
        let matcher = SkimMatcherV2::default().smart_case();
        let filter = filter.trim();
        hits.extend(
            system::SystemCommand::ALL
                .into_iter()
                .filter(|command| {
                    filter.is_empty() || matcher.fuzzy_match(command.label(), filter).is_some()
                })
                .map(|command| Hit {
                    title: command.label().to_owned(),
                    detail: "Command palette".to_owned(),
                    score: 0.0,
                    action: Action::System(command),
                }),
        );
    }

    if let Some((title, url)) = engines.find(query) {
        hits.push(Hit {
            title,
            detail: url.clone(),
            score: 0.0,
            action: Action::OpenUrl(url),
        });
    }

    hits
}

/// The default engine, shown when nothing on disk matches.
pub fn fallback(query: &str, engines: &web::Engines) -> Option<Hit> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    let url = engines.url_for(&engines.default, query)?;
    Some(Hit {
        title: format!("Search {} for \"{query}\"", engines.label(&engines.default)),
        detail: url.clone(),
        score: 0.0,
        action: Action::OpenUrl(url),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculator_result_comes_first() {
        let hits = hits("= 24 * 15", &web::Engines::default());
        assert_eq!(hits[0].title, "= 360");
        assert!(matches!(hits[0].action, Action::Copy(ref text) if text == "360"));
    }

    #[test]
    fn system_commands_are_exact_matches() {
        let engines = web::Engines::default();
        let found = hits("lock", &engines);
        assert_eq!(found.len(), 1);
        assert!(matches!(
            found[0].action,
            Action::System(system::SystemCommand::Lock)
        ));
        assert!(hits("lockdown", &engines).is_empty());
    }

    #[test]
    fn chevron_opens_the_command_palette() {
        let engines = web::Engines::default();
        assert_eq!(hits(">", &engines).len(), system::SystemCommand::ALL.len());
        let found = hits("> lock", &engines);
        assert_eq!(found.len(), 1);
        assert!(matches!(
            found[0].action,
            Action::System(system::SystemCommand::Lock)
        ));
    }

    #[test]
    fn web_prefix_creates_an_open_url_hit() {
        let hits = hits("g rust", &web::Engines::default());
        assert_eq!(hits.len(), 1);
        assert!(matches!(hits[0].action, Action::OpenUrl(ref url) if url.contains("rust")));
    }

    #[test]
    fn fallback_needs_a_query() {
        let engines = web::Engines::default();
        assert!(fallback("  ", &engines).is_none());
        assert!(fallback("qwertyuiop", &engines).is_some());
    }
}
