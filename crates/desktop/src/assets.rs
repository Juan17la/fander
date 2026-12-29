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
    UP = "arrow-up",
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
    HEART_FILL = "heart-fill",
    BOOKMARK = "bookmark-simple",
    BOOKMARK_FILL = "bookmark-simple-fill",
    COMMENT = "chat-circle",
    EYE = "eye",
    FILTER = "funnel-simple",
    TRANSLATE = "translate",
    ACTIVITY = "pulse",
    LISTS = "stack",
    LISTS_FILL = "stack-fill",
    LATER = "clock",
    LATER_FILL = "clock-fill",
    HISTORY = "clock-counter-clockwise",
    BELL = "bell-simple",
    BELL_FILL = "bell-simple-fill",
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(art) = path.strip_prefix("covers/") {
            return Ok(fander_core::covers::file(art).map(|s| Cow::Borrowed(s.as_bytes())));
        }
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
        "AtkinsonHyperlegible-Bold.ttf", "AtkinsonHyperlegible-BoldItalic.ttf", "Inter-Regular.ttf", "Inter-Medium.ttf",
        "Inter-SemiBold.ttf", "Inter-Bold.ttf", "SpaceGrotesk-Regular.ttf", "SpaceGrotesk-Medium.ttf",
        "SpaceGrotesk-SemiBold.ttf", "SpaceGrotesk-Bold.ttf"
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

/// Lets `img("https://…")` load story covers: each request on its own thread through core's client.
pub struct CoverClient;

impl gpui::http_client::HttpClient for CoverClient {
    fn type_name(&self) -> &'static str {
        "fander-covers"
    }

    fn user_agent(&self) -> Option<&gpui::http_client::http::HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&gpui::http_client::Url> {
        None
    }

    fn send(
        &self,
        req: gpui::http_client::Request<gpui::http_client::AsyncBody>,
    ) -> futures::future::BoxFuture<'static, anyhow::Result<gpui::http_client::Response<gpui::http_client::AsyncBody>>> {
        let (tx, rx) = futures::channel::oneshot::channel();
        let url = req.uri().to_string();
        std::thread::spawn(move || tx.send(fander_core::source::fetch_image(&url)));
        Box::pin(async move { Ok(gpui::http_client::Response::new(rx.await??.into())) })
    }
}
