//! OS media controls for read-aloud: media keys, headset buttons and the system's
//! now-playing panel (MPRIS on Linux, SMTC on Windows). Mirrors mobile's `media.dart`:
//! the audio still comes from the Rust narrator; this only shows its state and forwards buttons.

use gpui::Window;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use std::sync::mpsc::{Receiver, channel};

#[derive(Clone, PartialEq)]
pub enum Playing {
    Stopped,
    Paused,
    Playing,
}

/// What the panel shows: (chapter, book, voice, state).
pub type NowPlaying = (String, String, String, Playing);

pub struct Media {
    controls: MediaControls,
    events: Receiver<MediaControlEvent>,
    shown: Option<NowPlaying>,
}

impl Media {
    /// None when the OS service is unavailable (e.g. no D-Bus session); read-aloud works without it.
    pub fn new(window: &Window) -> Option<Self> {
        #[cfg(windows)]
        let hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            // Trait call spelled out: gpui's own Window::window_handle() returns an AnyWindowHandle.
            match HasWindowHandle::window_handle(window).ok()?.as_raw() {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
                _ => None,
            }
        };
        #[cfg(not(windows))]
        let (hwnd, _) = (None, window);
        let mut controls = MediaControls::new(PlatformConfig { display_name: "Fander", dbus_name: "fander", hwnd })
            .map_err(|e| eprintln!("media controls unavailable: {e:?}"))
            .ok()?;
        let (tx, events) = channel();
        controls.attach(move |e| drop(tx.send(e))).map_err(|e| eprintln!("media controls unavailable: {e:?}")).ok()?;
        Some(Self { controls, events, shown: None })
    }

    /// Buttons pressed since the last call.
    pub fn events(&self) -> Vec<MediaControlEvent> {
        self.events.try_iter().collect()
    }

    /// Updates the panel, only when something changed (called every tick).
    pub fn show(&mut self, now: NowPlaying) {
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        let (chapter, book, voice, state) = &now;
        let _ = self.controls.set_metadata(MediaMetadata { title: Some(chapter), album: Some(book), artist: Some(voice), ..Default::default() });
        let _ = self.controls.set_playback(match state {
            Playing::Stopped => MediaPlayback::Stopped,
            Playing::Paused => MediaPlayback::Paused { progress: None },
            Playing::Playing => MediaPlayback::Playing { progress: None },
        });
        self.shown = Some(now);
    }
}
