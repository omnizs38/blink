//! User configuration and persistent usage state, stored as TOML in the OS config dir.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

use crate::plugins::web::Engines;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Hotkey specification understood by `global-hotkey`, e.g. `Alt+Space`.
    pub hotkey: String,
    /// Extra files or directories to index.
    pub paths: Vec<PathBuf>,
    pub setup_complete: bool,
    pub previews: Previews,
    pub theme: Theme,
    pub web: Engines,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: crate::hotkey::DEFAULT.to_owned(),
            paths: Vec::new(),
            setup_complete: false,
            previews: Previews::default(),
            theme: Theme::default(),
            web: Engines::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Previews {
    /// Decode the selected image at full size without another keypress.
    pub idle: bool,
    /// Holding Space expands the selected image; a quick tap still types a space.
    pub hold_space: bool,
}

impl Default for Previews {
    fn default() -> Self {
        Self {
            idle: true,
            hold_space: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub background: String,
    pub text: String,
    pub muted: String,
    pub selection: String,
    pub width: f32,
    pub height: f32,
    pub radius: u8,
    pub font_size: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: "#16161a".to_owned(),
            text: "#e8e8ec".to_owned(),
            muted: "#7e7e8a".to_owned(),
            selection: "#2c2e38".to_owned(),
            width: 840.0,
            height: 520.0,
            radius: 14,
            font_size: 22.0,
        }
    }
}

impl Config {
    pub fn path() -> Result<PathBuf> {
        Ok(directory()?.join("config.toml"))
    }

    /// Reads the config, writing a default file on first run.
    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        if !path.exists() {
            let config = Self::default();
            config.save()?;
            return Ok(config);
        }
        let text = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let mut config: Self =
            toml::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
        if config.theme.width == 640.0 && config.theme.height == 420.0 {
            config.theme.width = 840.0;
            config.theme.height = 520.0;
        }
        Ok(config)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap_or(&path)).context("create config directory")?;
        let text = toml::to_string_pretty(self).context("serialise config")?;
        fs::write(&path, text).with_context(|| format!("write {}", path.display()))
    }
}

fn state_path() -> Result<PathBuf> {
    Ok(directory()?.join("state.toml"))
}

fn directory() -> Result<PathBuf> {
    directories::ProjectDirs::from("", "", "blink")
        .map(|dirs| dirs.config_dir().to_path_buf())
        .context("no home directory for Blink's config")
}

/// Usage statistics for frecency ranking: how often and how recently something was launched.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frecency {
    usage: Vec<Usage>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Usage {
    id: String,
    count: u32,
    /// Unix timestamp in seconds of the last launch.
    last: u64,
}

impl Frecency {
    /// Loads saved usage. A missing, unreadable or corrupt state file is not an error:
    /// ranking simply starts empty.
    pub fn load() -> Self {
        let Ok(path) = state_path() else {
            return Self::default();
        };
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        toml::from_str(&text).unwrap_or_default()
    }

    pub fn record(&mut self, id: &str, now: u64) {
        match self.usage.iter_mut().find(|usage| usage.id == id) {
            Some(usage) => {
                usage.count = usage.count.saturating_add(1);
                usage.last = now;
            }
            None => self.usage.push(Usage {
                id: id.to_owned(),
                count: 1,
                last: now,
            }),
        }
    }

    /// 0.0–1.0: frequency capped at ten launches, halved every 30 days without use.
    pub fn score(&self, id: &str, now: u64) -> f64 {
        let Some(usage) = self.usage.iter().find(|usage| usage.id == id) else {
            return 0.0;
        };
        let days = now.saturating_sub(usage.last) as f64 / 86_400.0;
        let recency = 0.5_f64.powf(days / 30.0);
        (f64::from(usage.count.min(10)) / 10.0) * recency
    }

    pub fn save(&self) -> Result<()> {
        let path = state_path()?;
        fs::create_dir_all(path.parent().unwrap_or(&path)).context("create state directory")?;
        let text = toml::to_string_pretty(self).context("serialise usage state")?;
        fs::write(&path, text).with_context(|| format!("write {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const NOW: u64 = 1_800_000_000;
    const DAY: u64 = 86_400;

    fn usage_of(frecency: &Frecency) -> HashMap<&str, &Usage> {
        frecency
            .usage
            .iter()
            .map(|usage| (usage.id.as_str(), usage))
            .collect()
    }

    #[test]
    fn config_roundtrips_through_toml() {
        let config = Config::default();
        let text = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed, config);
    }

    #[test]
    fn partial_config_keeps_defaults() {
        let config: Config = toml::from_str("hotkey = \"Ctrl+Space\"").unwrap();
        assert_eq!(config.hotkey, "Ctrl+Space");
        assert_eq!(config.theme.width, 840.0);
        assert_eq!(config.web.default, "ddg");
    }

    #[test]
    fn default_config_has_the_expected_shape() {
        let text = toml::to_string_pretty(&Config::default()).unwrap();
        assert!(text.contains("hotkey = \"Alt+Space\""));
        assert!(text.contains("[theme]"));
        assert!(text.contains("[web.prefixes]"));
    }

    #[test]
    fn frecency_favours_recent_and_frequent() {
        let mut frecency = Frecency::default();
        for _ in 0..5 {
            frecency.record("recent", NOW);
        }
        frecency.record("old", NOW - 120 * DAY);
        assert!(frecency.score("recent", NOW) > frecency.score("old", NOW));
        assert_eq!(frecency.score("never-used", NOW), 0.0);

        let before = frecency.score("recent", NOW);
        let later = frecency.score("recent", NOW + 60 * DAY);
        assert!(
            (later - before / 4.0).abs() < 1e-9,
            "two 30-day half-lives halve twice"
        );
    }

    #[test]
    fn record_accumulates() {
        let mut frecency = Frecency::default();
        frecency.record("x", NOW);
        frecency.record("x", NOW + 1);
        let usage = usage_of(&frecency);
        assert_eq!(usage["x"].count, 2);
        assert_eq!(usage["x"].last, NOW + 1);
    }
}
