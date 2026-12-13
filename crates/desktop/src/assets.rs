//! Icons and fonts compiled into the binary (no files to ship next to it).

use gpui::{App, AssetSource, Result, SharedString};
use std::borrow::Cow;

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        /// Phosphor icons (MIT, assets/icons/LICENSE-phosphor.txt) plus the authored Fander mark.
        pub mod icon {
            $(pub const $name: &str = concat!("icons/", $file, ".svg");)*
        }
        fn icon_bytes(path: &str) -> Option<&'static [u8]> {
            $(if path == icon::$name {
                return Some(include_bytes!(concat!("../assets/icons/", $file, ".svg")));
            })*
            None
        }
        #[cfg(test)]
        const ALL_ICONS: &[&str] = &[$(icon::$name),*];
    };
}

icons! {
    MARK = "fander-mark",
    LIBRARY = "books",
    LIBRARY_FILL = "books-fill",
    BOOK = "book-open",
    DOWNLOAD = "download-simple",
    DOWNLOAD_FILL = "download-simple-fill",
    SETTINGS = "gear-six",
    SETTINGS_FILL = "gear-six-fill",
    PLAY = "play-fill",
    PAUSE = "pause-fill",
    STOP = "stop-fill",
    CHEVRON_LEFT = "caret-left",
    CHEVRON_RIGHT = "caret-right",
    CHEVRON_DOWN = "caret-down",
    BACK = "arrow-left",
    CONTENTS = "list-bullets",
    TYPE = "text-aa",
    CLOSE = "x",
    CHECK = "check",
    PLUS = "plus",
    MINUS = "minus",
    MAXIMIZE = "square",
    TRASH = "trash",
    REFRESH = "arrows-clockwise",
    LINK = "link-simple",
    PASTE = "clipboard-text",
    SEARCH = "magnifying-glass",
    SPARKLE = "sparkle-fill",
    USER = "user",
    PREV = "skip-back-fill",
    NEXT = "skip-forward-fill",
    SPEED = "gauge",
    PALETTE = "palette",
    FOLDER = "folder-open",
    INFO = "info",
    WARNING = "warning-circle",
    DONE = "check-circle-fill",
    SPINNER = "circle-notch",
    LINES = "text-align-left",
    IMPORT = "file-arrow-up",
    VOLUME = "speaker-high",
    WAVE = "waveform",
    HEADPHONES = "headphones",
    HEADPHONES_FILL = "headphones-fill",
    HEART = "heart",
    EYE = "eye",
    FILTER = "funnel-simple",
    TRANSLATE = "translate",
    ACTIVITY = "pulse",
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(icon_bytes(path).map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

/// Registers the bundled fonts (OFL licensed, see assets/fonts/OFL-*.txt).
pub fn load_fonts(cx: &App) {
    macro_rules! fonts { ($($f:literal),*) => { vec![$(Cow::Borrowed(&include_bytes!(concat!("../assets/fonts/", $f))[..])),*] } }
    let fonts = fonts!(
        "Figtree-Regular.ttf", "Figtree-Italic.ttf", "Figtree-Medium.ttf", "Figtree-SemiBold.ttf", "Figtree-Bold.ttf",
        "Figtree-BoldItalic.ttf", "PT_Serif-Web-Regular.ttf", "PT_Serif-Web-Italic.ttf", "PT_Serif-Web-Bold.ttf",
        "PT_Serif-Web-BoldItalic.ttf", "CrimsonText-Regular.ttf", "CrimsonText-Italic.ttf", "CrimsonText-Bold.ttf",
        "CrimsonText-BoldItalic.ttf", "AtkinsonHyperlegible-Regular.ttf", "AtkinsonHyperlegible-Italic.ttf",
        "AtkinsonHyperlegible-Bold.ttf", "AtkinsonHyperlegible-BoldItalic.ttf"
    );
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("could not load bundled fonts: {e:#}");
    }
}

#[cfg(test)]
mod tests {
    #[::core::prelude::v1::test]
    fn every_icon_resolves() {
        for p in super::ALL_ICONS {
            assert!(super::icon_bytes(p).is_some_and(|b| b.starts_with(b"<svg")), "{p}");
        }
    }
}
