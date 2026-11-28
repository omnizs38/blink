use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui;
use tracing::warn;

use crate::action::Action;
use crate::config::{Config, Frecency};
use crate::indexer::AppEntry;
use crate::plugins::system::SystemCommand;
use crate::plugins::web::Engines;
use crate::search::{self, Hit};
use crate::ui::Style;
use crate::{hotkey, plugins, tray, ui};

pub struct Blink {
    query: String,
    entries: Vec<AppEntry>,
    hits: Vec<Hit>,
    selected: usize,
    scroll_selected: bool,
    index: search::Index,
    engines: Engines,
    style: Style,
    frecency: Frecency,
    hotkeys: Option<hotkey::Hotkey>,
    tray: Option<tray::Tray>,
    visible: bool,
    /// Whether the window has held focus since it was last shown. Focus loss only hides the
    /// launcher after this, otherwise a window that never received focus would hide itself.
    had_focus: bool,
    focus_input: bool,
    centered: bool,
    /// eframe shows the window after the first painted frame even when it is created hidden,
    /// so hide it again for the first couple of frames.
    boot_hides: u8,
}

impl Blink {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config) -> Self {
        let style = Style::from_theme(&config.theme);
        ui::install(&cc.egui_ctx, &style);

        let hotkeys = match hotkey::Hotkey::register(&config.hotkey) {
            Ok(hotkeys) => Some(hotkeys),
            Err(err) => {
                warn!("global hotkey unavailable: {err:#}");
                None
            }
        };
        let tray = match tray::Tray::new() {
            Ok(tray) => Some(tray),
            Err(err) => {
                warn!("system tray unavailable: {err:#}");
                None
            }
        };

        // The window starts hidden; keep `logic` ticking so hotkey and tray events are handled.
        cc.egui_ctx
            .request_repaint_after(Duration::from_millis(100));

        Self {
            query: String::new(),
            entries: Vec::new(),
            hits: Vec::new(),
            selected: 0,
            scroll_selected: false,
            index: search::Index::new(config.paths),
            engines: config.web,
            style,
            frecency: Frecency::load(),
            hotkeys,
            tray,
            visible: false,
            had_focus: false,
            focus_input: false,
            centered: false,
            boot_hides: 2,
        }
    }

    fn summon(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.visible = true;
        self.had_focus = false;
        self.focus_input = true;
        ctx.request_repaint();
    }

    fn dismiss(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.visible = false;
        self.had_focus = false;
        self.query.clear();
        self.refresh();
    }

    fn refresh(&mut self) {
        let apps = search::rank(&self.entries, &self.query, &self.frecency, now());
        let mut hits = plugins::hits(&self.query, &self.engines);
        if apps.is_empty() && hits.is_empty() {
            hits.extend(plugins::fallback(&self.query, &self.engines));
        }
        hits.extend(apps);
        self.hits = hits;
        self.selected = 0;
        self.scroll_selected = true;
        tracing::debug!(hits = self.hits.len(), query = %self.query, "results refreshed");
    }

    fn execute(&mut self, ctx: &egui::Context) {
        let Some(hit) = self.hits.get(self.selected).cloned() else {
            return;
        };
        let outcome = match hit.action {
            Action::App(entry) => {
                let id = entry.id();
                let outcome = entry.launch();
                if outcome.is_ok() {
                    self.frecency.record(&id, now());
                    if let Err(err) = self.frecency.save() {
                        warn!("cannot save usage: {err:#}");
                    }
                }
                outcome
            }
            Action::Copy(text) => {
                ctx.copy_text(text);
                Ok(())
            }
            Action::OpenUrl(url) => {
                open::that_detached(&url).map_err(|err| anyhow::anyhow!("open {url}: {err}"))
            }
            Action::System(SystemCommand::Quit) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            Action::System(SystemCommand::ReloadIndex) => {
                self.index.reload();
                Ok(())
            }
            Action::System(command) => command.run(),
        };
        match outcome {
            Ok(()) => self.dismiss(ctx),
            Err(err) => warn!("failed to run {}: {err:#}", hit.title),
        }
    }

    /// Centres the fixed-size window on the monitor it currently sits on.
    fn center(&mut self, ctx: &egui::Context) {
        let (Some(monitor), Some(outer)) = (
            ctx.input(|i| i.viewport().monitor_size),
            ctx.input(|i| i.viewport().outer_rect),
        ) else {
            return;
        };
        // egui reports the monitor size in physical pixels but window positions in points.
        let monitor = monitor / ctx.pixels_per_point();
        if monitor.x <= 0.0 || monitor.y <= 0.0 {
            return;
        }
        // egui does not expose the monitor origin; assume monitors are laid out on a grid
        // sized like the current one. Good enough for the common side-by-side setup.
        let origin = egui::pos2(
            (outer.min.x / monitor.x).floor() * monitor.x,
            (outer.min.y / monitor.y).floor() * monitor.y,
        );
        let pos = origin
            + egui::vec2(
                (monitor.x - self.style.width) / 2.0,
                (monitor.y - self.style.height) * 0.3,
            );
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        self.centered = true;
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        let Some(action) = self.tray.as_ref().and_then(tray::Tray::poll) else {
            return;
        };
        match action {
            tray::Action::Show => self.summon(ctx),
            tray::Action::Settings => {
                let opened = Config::path().and_then(|path| {
                    open::that_detached(&path)
                        .map_err(|err| anyhow::anyhow!("open {}: {err}", path.display()))
                });
                if let Err(err) = opened {
                    warn!("cannot open settings: {err:#}");
                }
            }
            tray::Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    fn handle_keys(&mut self, ui: &egui::Ui) {
        let (down, up, tab, enter) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowDown)
                    || (i.modifiers.ctrl && i.key_pressed(egui::Key::J)),
                i.key_pressed(egui::Key::ArrowUp)
                    || (i.modifiers.ctrl && i.key_pressed(egui::Key::K)),
                i.key_pressed(egui::Key::Tab),
                i.key_pressed(egui::Key::Enter),
            )
        });

        let count = self.hits.len();
        if count > 0 && down {
            self.selected = (self.selected + 1) % count;
            self.scroll_selected = true;
        }
        if count > 0 && up {
            self.selected = (self.selected + count - 1) % count;
            self.scroll_selected = true;
        }
        if tab {
            if let Some(hit) = self.hits.get(self.selected) {
                // Only app names are worth completing; plugin rows are already whole queries.
                if matches!(hit.action, Action::App(_)) {
                    self.query = hit.title.clone();
                    self.focus_input = true;
                    self.refresh();
                }
            }
        }
        if enter && !self.query.trim().is_empty() {
            self.execute(ui.ctx());
        }
    }
}

impl eframe::App for Blink {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(100));

        if let Some(entries) = self.index.poll() {
            self.entries = entries;
            self.refresh();
        }

        if self.hotkeys.as_ref().is_some_and(hotkey::Hotkey::pressed) {
            if self.visible {
                self.dismiss(ctx);
            } else {
                self.summon(ctx);
            }
        }
        self.handle_tray(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.dismiss(ui.ctx());
            return;
        }
        if !self.centered {
            self.center(ui.ctx());
        }
        self.handle_keys(ui);

        let placeholder = if self.index.loading() {
            "Indexing applications..."
        } else if self.entries.is_empty() {
            "No applications found"
        } else {
            "No matches"
        };
        let mut clicked = None;
        let mut edited = false;

        ui::shell(ui, &self.style, |ui| {
            let search = ui::search(ui, &self.style, &mut self.query);
            if self.focus_input {
                search.request_focus();
                self.focus_input = false;
            }
            edited = search.changed();
            ui.add_space(6.0);
            ui.separator();

            let list_height = (ui.available_height() - 28.0).max(60.0);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), list_height),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if self.hits.is_empty() {
                                ui.add_space(48.0);
                                ui.vertical_centered(|ui| ui::hint(ui, &self.style, placeholder));
                            }
                            for (i, hit) in self.hits.iter().enumerate() {
                                let response = ui::row(
                                    ui,
                                    &self.style,
                                    &hit.title,
                                    &hit.detail,
                                    i == self.selected,
                                    self.scroll_selected && i == self.selected,
                                );
                                if response.clicked() {
                                    clicked = Some(i);
                                }
                            }
                            self.scroll_selected = false;
                        });
                },
            );
            ui::hint(
                ui,
                &self.style,
                "Arrows / Ctrl+J K  navigate    Enter  open    Tab  complete    Esc  hide",
            );
        });

        if let Some(i) = clicked {
            self.selected = i;
            self.execute(ui.ctx());
            return;
        }
        if edited {
            self.refresh();
        }

        if self.visible {
            match ui.input(|i| i.viewport().focused) {
                Some(true) => self.had_focus = true,
                Some(false) if self.had_focus => self.dismiss(ui.ctx()),
                _ => {}
            }
        }

        if !self.visible && self.boot_hides > 0 {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.boot_hides -= 1;
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Color32::TRANSPARENT.to_normalized_gamma_f32()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}
