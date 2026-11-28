#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod action;
mod app;
mod config;
mod hotkey;
mod indexer;
mod plugins;
mod search;
mod tray;
mod ui;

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
    let style = ui::Style::from_theme(&config.theme);

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Blink")
            .with_inner_size([style.width, style.height])
            .with_min_inner_size([style.width, style.height])
            .with_max_inner_size([style.width, style.height])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_active(false)
            .with_visible(false),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Blink",
        options,
        Box::new(move |cc| Ok(Box::new(app::Blink::new(cc, config)))),
    )
    .map_err(|err| anyhow::anyhow!("failed to run Blink: {err}"))
}
