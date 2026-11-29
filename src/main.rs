#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

#[cfg(not(any(windows, target_os = "macos")))]
compile_error!("Blink supports Windows (WinUI 3) and macOS (AppKit) only");

mod action;
mod app;
mod config;
mod hotkey;
mod indexer;
mod plugins;
mod search;
mod ui;
#[cfg(windows)]
mod win32;

use anyhow::Result;
use tracing::warn;
use tracing_subscriber::EnvFilter;

use config::Config;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::load().unwrap_or_else(|err| {
        warn!("using default configuration: {err:#}");
        Config::default()
    });
    app::run(config);
    Ok(())
}
