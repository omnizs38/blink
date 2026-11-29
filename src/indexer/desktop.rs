//! Minimal freedesktop `.desktop` handling, shared by the Linux scanner and its tests.

use std::process::Command;

use anyhow::{Context as _, Result};

#[derive(Debug, PartialEq, Eq)]
pub struct DesktopEntry {
    pub name: String,
    pub exec: String,
}

/// Parses the `[Desktop Entry]` group. Returns `None` for entries that should not
/// be shown in a launcher (hidden, `NoDisplay`, or needing a terminal).
pub fn parse(text: &str) -> Option<DesktopEntry> {
    let mut name = None;
    let mut exec = None;
    let mut hidden = false;
    let mut terminal = false;
    let mut in_group = false;

    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_group = line == "[Desktop Entry]";
            continue;
        }
        if !in_group {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "Name" => name = Some(value.trim().to_owned()),
            "Exec" => exec = Some(value.trim().to_owned()),
            "NoDisplay" | "Hidden" => hidden |= value.trim() == "true",
            "Terminal" => terminal |= value.trim() == "true",
            _ => {}
        }
    }

    if hidden || terminal {
        return None;
    }
    Some(DesktopEntry {
        name: name?,
        exec: exec?,
    })
}

/// Removes `%f`/`%U` and friends from an `Exec` line, keeping a literal `%%`.
pub fn strip_field_codes(exec: &str) -> String {
    let mut out = String::with_capacity(exec.len());
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some(_) => {}
            None => break,
        }
    }
    out.trim().to_owned()
}

/// Starts a `.desktop` command detached from the launcher.
pub fn spawn(exec: &str) -> Result<()> {
    let command = strip_field_codes(exec);
    anyhow::ensure!(!command.is_empty(), "empty Exec line");
    // The Exec line comes from an installed .desktop file, i.e. the same trust level
    // as launching it from the desktop environment. A shell is needed for quoted
    // arguments and `env` prefixes.
    Command::new("sh")
        .arg("-c")
        .arg(format!("{command} >/dev/null 2>&1 &"))
        .spawn()
        .with_context(|| format!("spawn {command:?}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_minimal_entry() {
        let text = "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox %u\n";
        let entry = parse(text).unwrap();
        assert_eq!(
            entry,
            DesktopEntry {
                name: "Firefox".into(),
                exec: "firefox %u".into()
            }
        );
    }

    #[test]
    fn ignores_hidden_entries() {
        assert!(parse("[Desktop Entry]\nName=X\nExec=x\nNoDisplay=true\n").is_none());
        assert!(parse("[Desktop Entry]\nName=X\nExec=x\nHidden=true\n").is_none());
        assert!(parse("[Desktop Entry]\nName=X\nExec=x\nTerminal=true\n").is_none());
    }

    #[test]
    fn ignores_other_groups() {
        let text =
            "[Desktop Action new]\nName=Nope\nExec=nope\n[Desktop Entry]\nName=Yes\nExec=yes\n";
        assert_eq!(parse(text).unwrap().name, "Yes");
    }

    #[test]
    fn strips_field_codes() {
        assert_eq!(strip_field_codes("firefox %u"), "firefox");
        assert_eq!(
            strip_field_codes("code --new-window %F"),
            "code --new-window"
        );
        assert_eq!(strip_field_codes("foo %% bar"), "foo % bar");
    }
}
