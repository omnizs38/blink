use eframe::egui;

use crate::config;

/// Resolved visual theme. Sizes are in egui points.
#[derive(Clone, Debug)]
pub struct Style {
    pub background: egui::Color32,
    pub text: egui::Color32,
    pub muted: egui::Color32,
    pub selection: egui::Color32,
    pub radius: u8,
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            background: egui::Color32::from_rgb(22, 22, 26),
            text: egui::Color32::from_rgb(232, 232, 236),
            muted: egui::Color32::from_rgb(126, 126, 138),
            selection: egui::Color32::from_rgb(44, 46, 56),
            radius: 14,
            width: 640.0,
            height: 420.0,
            font_size: 22.0,
        }
    }
}

impl Style {
    /// Uses the configured values that parse, the built-in default for anything invalid.
    pub fn from_theme(theme: &config::Theme) -> Self {
        let default = Self::default();
        Self {
            background: parse_color(&theme.background).unwrap_or(default.background),
            text: parse_color(&theme.text).unwrap_or(default.text),
            muted: parse_color(&theme.muted).unwrap_or(default.muted),
            selection: parse_color(&theme.selection).unwrap_or(default.selection),
            radius: theme.radius.min(40),
            width: theme.width.clamp(320.0, 2000.0),
            height: theme.height.clamp(200.0, 1600.0),
            font_size: theme.font_size.clamp(10.0, 40.0),
        }
    }
}

/// `#rrggbb` or `#rrggbbaa`.
pub fn parse_color(hex: &str) -> Option<egui::Color32> {
    let hex = hex.trim().trim_start_matches('#');
    let byte = |range: std::ops::Range<usize>| u8::from_str_radix(hex.get(range)?, 16).ok();
    match hex.len() {
        6 => Some(egui::Color32::from_rgb(
            byte(0..2)?,
            byte(2..4)?,
            byte(4..6)?,
        )),
        8 => Some(egui::Color32::from_rgba_unmultiplied(
            byte(0..2)?,
            byte(2..4)?,
            byte(4..6)?,
            byte(6..8)?,
        )),
        _ => None,
    }
}

fn panel(style: &Style) -> egui::Frame {
    egui::Frame::new()
        .fill(style.background)
        .corner_radius(egui::CornerRadius::same(style.radius))
        .inner_margin(egui::Margin::same(16))
}

/// Base visual style: the window is transparent, everything is drawn by the panel.
pub fn install(ctx: &egui::Context, style: &Style) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.all_styles_mut(|s| {
        s.visuals.override_text_color = Some(style.text);
        s.visuals.selection.bg_fill = style.selection;
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.interact_size.y = 0.0;
    });
}

/// The search input. Returns the underlying response so the caller can request focus.
pub fn search(ui: &mut egui::Ui, style: &Style, query: &mut String) -> egui::Response {
    let text = egui::TextEdit::singleline(query)
        .hint_text("Search apps, type = for math, g to search the web")
        .font(egui::FontId::proportional(style.font_size))
        .desired_width(f32::INFINITY)
        .margin(egui::Margin::symmetric(6, 10))
        .frame(egui::Frame::NONE);
    ui.add(text)
}

pub fn hint(ui: &mut egui::Ui, style: &Style, text: &str) {
    ui.label(egui::RichText::new(text).color(style.muted).size(13.0));
}

/// One fixed-height result row. `scroll` brings the row into view (used for keyboard navigation).
pub fn row(
    ui: &mut egui::Ui,
    style: &Style,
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
        ui.painter().rect_filled(rect, 8.0, style.selection);
    }
    let painter = ui
        .painter()
        .with_clip_rect(rect.shrink2(egui::vec2(0.0, 1.0)));
    painter.text(
        rect.left_top() + egui::vec2(12.0, 7.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(16.0),
        style.text,
    );
    painter.text(
        rect.left_top() + egui::vec2(12.0, 28.0),
        egui::Align2::LEFT_TOP,
        detail,
        egui::FontId::proportional(11.5),
        style.muted,
    );
    response
}

/// Draws the launcher panel and fills it with `content`.
pub fn shell(ui: &mut egui::Ui, style: &Style, content: impl FnOnce(&mut egui::Ui)) {
    panel(style).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        content(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rgb_and_rgba_colors() {
        assert_eq!(
            parse_color("#16161a"),
            Some(egui::Color32::from_rgb(22, 22, 26))
        );
        assert_eq!(
            parse_color("FF0000"),
            Some(egui::Color32::from_rgb(255, 0, 0))
        );
        assert_eq!(
            parse_color("#00ff0080"),
            Some(egui::Color32::from_rgba_unmultiplied(0, 255, 0, 128))
        );
    }

    #[test]
    fn rejects_bad_colors() {
        assert_eq!(parse_color(""), None);
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("#gggggg"), None);
    }

    #[test]
    fn bad_theme_values_fall_back_to_defaults() {
        let theme = config::Theme {
            background: "nope".to_owned(),
            width: 10.0,
            ..config::Theme::default()
        };
        let style = Style::from_theme(&theme);
        assert_eq!(style.background, Style::default().background);
        assert_eq!(style.width, 320.0);
    }
}
