use std::time::Duration;

use eframe::egui;
use tracing::warn;

use crate::{hotkey, tray, ui};

pub struct Blink {
    query: String,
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
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::install(&cc.egui_ctx);

        let hotkeys = match hotkey::Hotkey::register(hotkey::DEFAULT) {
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
        tracing::debug!("hiding launcher");
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.visible = false;
        self.had_focus = false;
        self.query.clear();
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
                (monitor.x - ui::WIDTH) / 2.0,
                (monitor.y - ui::HEIGHT) * 0.3,
            );
        tracing::debug!(
            ?monitor,
            ?outer,
            ppp = ctx.pixels_per_point(),
            ?pos,
            "centering window"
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
            tray::Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }
}

impl eframe::App for Blink {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(100));

        if self.hotkeys.as_ref().is_some_and(hotkey::Hotkey::pressed) {
            tracing::debug!("summon hotkey pressed");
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

        ui::shell(ui, |ui| {
            let search = ui::search(ui, &mut self.query);
            if self.focus_input {
                search.request_focus();
                self.focus_input = false;
            }
            ui.add_space(6.0);
            ui.separator();
            ui::centered_placeholder(ui, "Indexing arrives in the next change.");
        });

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
