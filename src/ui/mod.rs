use eframe::egui;

pub const WIDTH: f32 = 640.0;
pub const HEIGHT: f32 = 420.0;

pub const BG: egui::Color32 = egui::Color32::from_rgb(22, 22, 26);
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(232, 232, 236);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(126, 126, 138);
pub const SELECTION: egui::Color32 = egui::Color32::from_rgb(44, 46, 56);

fn panel() -> egui::Frame {
    egui::Frame::new()
        .fill(BG)
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(16))
}

/// Base visual style: the window is transparent, everything is drawn by the panel.
pub fn install(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.all_styles_mut(|style| {
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.selection.bg_fill = SELECTION;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.interact_size.y = 0.0;
    });
}

/// The search input. Returns the underlying response so the caller can request focus.
pub fn search(ui: &mut egui::Ui, query: &mut String) -> egui::Response {
    let text = egui::TextEdit::singleline(query)
        .hint_text("Search apps, type = for math, g to search the web")
        .font(egui::FontId::proportional(22.0))
        .desired_width(f32::INFINITY)
        .margin(egui::Margin::symmetric(6, 10))
        .frame(egui::Frame::NONE);
    ui.add(text)
}

pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(MUTED).size(13.0));
}

/// One fixed-height result row. `scroll` brings the row into view (used for keyboard navigation).
pub fn row(
    ui: &mut egui::Ui,
    title: &str,
    detail: &str,
    selected: bool,
    scroll: bool,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
    if scroll {
        response.scroll_to_me(Some(egui::Align::Center));
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    if selected {
        ui.painter().rect_filled(rect, 8.0, SELECTION);
    }
    let painter = ui
        .painter()
        .with_clip_rect(rect.shrink2(egui::vec2(0.0, 1.0)));
    painter.text(
        rect.left_top() + egui::vec2(12.0, 7.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(16.0),
        TEXT,
    );
    painter.text(
        rect.left_top() + egui::vec2(12.0, 28.0),
        egui::Align2::LEFT_TOP,
        detail,
        egui::FontId::proportional(11.5),
        MUTED,
    );
    response
}

/// Draws the launcher panel and fills it with `content`.
pub fn shell(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    panel().show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        content(ui);
    });
}
