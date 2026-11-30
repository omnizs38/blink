//! Result rows. Everything else uses WinUI's own theme, fonts and Mica backdrop.

use std::path::PathBuf;

use mitsuami::prelude::*;

const TAGLINES: [&str; 20] = [
    "blink is waiting for your command",
    "blink is as fast as the speed of light",
    "blink never blinks first",
    "blink has nothing to find, yet",
    "blink is ready when you are",
    "blink saw nothing, but it is looking",
    "blink thinks faster than you type",
    "blink is one keystroke away",
    "blink is listening",
    "blink found nothing this time",
    "blink is quicker than a double-click",
    "blink has a good memory for apps",
    "blink is warming up its thumbs",
    "blink is hunting for that app",
    "blink refuses to make things up",
    "blink is between two blinks",
    "blink is keeping the lights on",
    "blink wishes it had a result for you",
    "blink is sharper than a spotlight",
    "blink can calculate too: try = 24 * 15",
];

pub fn tagline() -> &'static str {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos())
        .unwrap_or_default();
    TAGLINES[nanos as usize % TAGLINES.len()]
}

pub fn result_row(title: String, detail: String, file: Option<PathBuf>) -> impl View {
    let mut row = Row::new()
        .padding_x(Spacing::Md)
        .gap(10.0)
        .align(Align::Center);
    if let Some(file) = file {
        row = row.child(FileIcon::new(file).icon_size(32.0).thumbnail(true));
    }
    row.child(
        Column::new().grow(1.0).children((
            Text::new(title).text_style(TextStyle::Body),
            Text::new(detail)
                .text_style(TextStyle::Caption)
                .max_lines(1),
        )),
    )
}
