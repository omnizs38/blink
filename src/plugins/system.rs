//! Built-in system commands, selected by typing their name exactly.

use anyhow::{Context as _, Result};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemCommand {
    Lock,
    Sleep,
    Restart,
    ReloadIndex,
    OpenSettings,
    Quit,
}

impl SystemCommand {
    pub const ALL: [Self; 6] = [
        Self::Lock,
        Self::Sleep,
        Self::Restart,
        Self::ReloadIndex,
        Self::OpenSettings,
        Self::Quit,
    ];

    pub fn parse(query: &str) -> Option<Self> {
        match query.trim().to_ascii_lowercase().as_str() {
            "lock" => Some(Self::Lock),
            "sleep" | "suspend" => Some(Self::Sleep),
            "restart" | "reboot" => Some(Self::Restart),
            "reload index" | "reload" => Some(Self::ReloadIndex),
            "settings" => Some(Self::OpenSettings),
            "quit" | "exit" => Some(Self::Quit),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lock => "Lock screen",
            Self::Sleep => "Sleep",
            Self::Restart => "Restart computer",
            Self::ReloadIndex => "Reload application index",
            Self::OpenSettings => "Open settings",
            Self::Quit => "Quit Blink",
        }
    }

    pub fn run(self) -> Result<()> {
        match self {
            Self::ReloadIndex | Self::Quit => Ok(()), // handled by the launcher itself
            Self::OpenSettings => Ok(open::that_detached(crate::config::Config::path()?)?),
            Self::Lock => lock(),
            Self::Sleep => sleep(),
            Self::Restart => restart(),
        }
    }
}

#[cfg(target_os = "windows")]
fn run(program: &str, args: &[&str]) -> Result<()> {
    Command::new(program)
        .args(args)
        .spawn()
        .with_context(|| format!("run {program}"))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn lock() -> Result<()> {
    run("rundll32.exe", &["user32.dll,LockWorkStation"])
}

#[cfg(target_os = "windows")]
fn sleep() -> Result<()> {
    run("rundll32.exe", &["powrprof.dll,SetSuspendState", "0,1,0"])
}

#[cfg(target_os = "windows")]
fn restart() -> Result<()> {
    run("shutdown", &["/r", "/t", "0"])
}

#[cfg(target_os = "linux")]
fn shell(command: &str) -> Result<()> {
    Command::new("sh")
        .arg("-c")
        .arg(command)
        .spawn()
        .with_context(|| format!("run {command}"))?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn lock() -> Result<()> {
    shell("loginctl lock-session || xdg-screensaver lock")
}

#[cfg(target_os = "linux")]
fn sleep() -> Result<()> {
    shell("systemctl suspend")
}

#[cfg(target_os = "linux")]
fn restart() -> Result<()> {
    shell("systemctl reboot")
}

#[cfg(target_os = "macos")]
fn shell(command: &str) -> Result<()> {
    Command::new("sh")
        .arg("-c")
        .arg(command)
        .spawn()
        .with_context(|| format!("run {command}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn lock() -> Result<()> {
    shell(
        r#"/System/Library/CoreServices/Menu\ Extras/User.menu/Contents/Resources/CGSession -suspend"#,
    )
}

#[cfg(target_os = "macos")]
fn sleep() -> Result<()> {
    shell("pmset sleepnow")
}

#[cfg(target_os = "macos")]
fn restart() -> Result<()> {
    shell("osascript -e 'tell app \"System Events\" to restart'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_commands() {
        assert_eq!(SystemCommand::parse("lock"), Some(SystemCommand::Lock));
        assert_eq!(SystemCommand::parse("  LOCK "), Some(SystemCommand::Lock));
        assert_eq!(
            SystemCommand::parse("reload index"),
            Some(SystemCommand::ReloadIndex)
        );
        assert_eq!(SystemCommand::parse("quit"), Some(SystemCommand::Quit));
    }

    #[test]
    fn ignores_commands_that_only_start_alike() {
        assert_eq!(SystemCommand::parse("lockdown"), None);
        assert_eq!(SystemCommand::parse("quit now"), None);
        assert_eq!(SystemCommand::parse(""), None);
    }
}
