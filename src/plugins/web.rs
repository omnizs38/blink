//! Web search triggers, e.g. `g rust trait objects`.

use std::collections::BTreeMap;

use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Engines {
    /// Prefix (first word of the query) to URL template containing `{query}`.
    pub prefixes: BTreeMap<String, String>,
    pub default: String,
}

impl Default for Engines {
    fn default() -> Self {
        let prefixes = BTreeMap::from([
            (
                "g".to_owned(),
                "https://www.google.com/search?q={query}".to_owned(),
            ),
            (
                "ddg".to_owned(),
                "https://duckduckgo.com/?q={query}".to_owned(),
            ),
            (
                "gh".to_owned(),
                "https://github.com/search?q={query}".to_owned(),
            ),
        ]);
        Self {
            prefixes,
            default: "ddg".to_owned(),
        }
    }
}

impl Engines {
    /// `(title, url)` when `query` starts with a known prefix, e.g. `g rust`.
    pub fn find(&self, query: &str) -> Option<(String, String)> {
        let (prefix, rest) = query.trim().split_once(char::is_whitespace)?;
        let rest = rest.trim();
        if rest.is_empty() {
            return None;
        }
        let url = self.url_for(prefix, rest)?;
        Some((format!("Search {} for \"{rest}\"", self.label(prefix)), url))
    }

    pub fn url_for(&self, prefix: &str, query: &str) -> Option<String> {
        let template = self.prefixes.get(prefix)?;
        let encoded = utf8_percent_encode(query, NON_ALPHANUMERIC).to_string();
        Some(template.replace("{query}", &encoded))
    }

    pub fn label(&self, prefix: &str) -> String {
        match prefix {
            "g" => "Google".to_owned(),
            "ddg" => "DuckDuckGo".to_owned(),
            "gh" => "GitHub".to_owned(),
            other => other.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_builds_encoded_url() {
        let engines = Engines::default();
        let (title, url) = engines.find("gh rust trait objects").unwrap();
        assert!(title.contains("GitHub"));
        assert_eq!(url, "https://github.com/search?q=rust%20trait%20objects");
    }

    #[test]
    fn unknown_or_empty_prefix_is_ignored() {
        let engines = Engines::default();
        assert!(engines.find("x something").is_none());
        assert!(engines.find("g").is_none());
        assert!(engines.find("g   ").is_none());
        assert!(engines.find("no-prefix-at-all").is_none());
    }

    #[test]
    fn special_characters_are_encoded() {
        let engines = Engines::default();
        let url = engines.url_for("g", "a&b=c").unwrap();
        assert_eq!(url, "https://www.google.com/search?q=a%26b%3Dc");
    }
}
