//! Result rows, image previews and keyboard hints. Everything else uses the native theme.

use std::path::{Path, PathBuf};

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

pub fn is_image(path: &Path) -> bool {
    const EXTENSIONS: [&str; 10] = [
        "png", "jpg", "jpeg", "gif", "bmp", "webp", "ico", "tif", "tiff", "heic",
    ];
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// The original file, not a thumbnail; opacity is animated by the launcher's frame clock.
pub fn preview_image(path: Signal<Option<PathBuf>>, opacity: impl IntoValue<f32>) -> Image {
    let label_path = path;
    let image = Image::new(move || ImageSource::File(path.get().unwrap_or_default()))
        .label(move || {
            label_path
                .get()
                .and_then(|path| {
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| "Image preview".to_owned())
        })
        .fit(ImageFit::Contain);
    #[cfg(windows)]
    let image = image.native(mitsuami::winui::tweak_with(
        opacity,
        |image: &mitsuami::winui::bindings::Image, opacity| {
            use mitsuami::winui::windows_core::Interface as _;

            image
                .cast::<mitsuami::winui::bindings::IUIElement>()?
                .SetOpacity(f64::from(*opacity))
        },
    ));
    #[cfg(target_os = "macos")]
    let image = image.native(mitsuami::appkit::tweak_with(
        opacity,
        |image: &mitsuami::appkit::objc2_app_kit::NSImageView, opacity| {
            image.setAlphaValue(f64::from(*opacity));
        },
    ));
    image
}

pub fn key_hint(key: &'static str, action: &'static str) -> Container {
    Row::new().gap(8.0).align(Align::Center).children((
        Group::new().child(
            Text::new(key)
                .text_style(TextStyle::Caption)
                .weight(FontWeight::Semibold),
        ),
        Text::new(action)
            .text_style(TextStyle::Caption)
            .color(Color::SecondaryLabel),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_image_extensions_get_full_previews() {
        assert!(is_image(Path::new("Holiday.PNG")));
        assert!(is_image(Path::new("scan.jpeg")));
        assert!(!is_image(Path::new("image.png.exe")));
        assert!(!is_image(Path::new("notes.txt")));
        assert!(!is_image(Path::new("no-extension")));
    }
}
