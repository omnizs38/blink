//! Result rows. Everything else uses WinUI's own theme, fonts and Mica backdrop.

use mitsuami::prelude::*;

pub fn result_row(title: String, detail: String) -> impl View {
    Row::new()
        .padding_x(Spacing::Md)
        .padding_y(Spacing::Xs)
        .align(Align::Center)
        .child(
            Column::new().grow(1.0).gap(2.0).children((
                Text::new(title).text_style(TextStyle::Body),
                Text::new(detail)
                    .text_style(TextStyle::Caption)
                    .max_lines(1),
            )),
        )
}
