//! User preferences (persisted in the library's settings table) and the Material-style
//! tonal color roles derived from them: pastel seeds, light and dark.

use fander_core::library::Library;
use fander_core::{translate, tts};
use gpui::{Global, Hsla, Rgba, hsla, rgb};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppTheme {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageTheme {
    /// Follows the app theme (Night in dark, Paper in light).
    Auto,
    Night,
    Black,
    Sepia,
    Paper,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
/// Scroll one chapter at a time, scroll straight through every chapter, turn pages, or two pages
/// side by side (as the phone app's layouts; the same names are stored).
pub enum ReadMode {
    Scroll,
    Continuous,
    Pages,
    TwoPages,
}

impl ReadMode {
    pub fn paged(self) -> bool {
        matches!(self, Self::Pages | Self::TwoPages)
    }

    fn key(self) -> &'static str {
        match self {
            Self::Scroll => "scroll",
            Self::Continuous => "continuous",
            Self::Pages => "pages",
            Self::TwoPages => "twoPages",
        }
    }

    fn from_key(key: Option<&str>) -> Self {
        [Self::Continuous, Self::Pages, Self::TwoPages].into_iter().find(|m| Some(m.key()) == key).unwrap_or(Self::Scroll)
    }
}

pub const PAGE_THEMES: [(PageTheme, &str); 5] = [
    (PageTheme::Auto, "Auto"),
    (PageTheme::Night, "Night"),
    (PageTheme::Black, "Black"),
    (PageTheme::Sepia, "Sepia"),
    (PageTheme::Paper, "Paper"),
];

/// Reading fonts bundled with the app: (family name, label).
pub const FONTS: [(&str, &str); 4] = [
    ("PT Serif", "PT Serif"),
    ("Crimson Text", "Crimson"),
    ("Atkinson Hyperlegible", "Atkinson"),
    ("Figtree", "Figtree"),
];
pub const UI_FONT: &str = "Figtree";

/// Pastel seed colors. Tonal roles are generated from the hue, so each reads in both themes.
pub const SWATCHES: [(u32, &str); 10] = [
    (0xA8A4FF, "Periwinkle"),
    (0xC9A7F5, "Lavender"),
    (0xF7A8C4, "Blush"),
    (0xFFB59A, "Peach"),
    (0xF5D98B, "Butter"),
    (0xB6D99A, "Pistachio"),
    (0x9FD9C2, "Mint"),
    (0x9CCBF5, "Sky"),
    (0xFF9E9E, "Coral"),
    (0xC5C0D8, "Mist"),
];

#[derive(Clone, Debug)]
pub struct Prefs {
    pub name: String,
    pub onboarded: bool,
    pub app_theme: AppTheme,
    pub primary: u32,
    pub secondary: u32,
    pub font: usize,
    pub font_size: f32,
    pub line_height: f32,
    pub width: f32,
    pub page_theme: PageTheme,
    pub mode: ReadMode,
    pub read_aloud: bool,
    pub voice: i32,
    pub speed: f32,
    pub auto_continue: bool,
    pub reduce_motion: bool,
    /// Languages the user reads and listens in (codes from `translate::LANGS`), never empty.
    pub languages: Vec<String>,
    /// Chapters after the current one to translate in the background (one of `AHEAD_CHOICES`).
    pub translate_ahead: usize,
}

/// What the translating dialog offers for "translate ahead"; same values on mobile.
pub const AHEAD_CHOICES: [(usize, &str); 4] = [(0, "Off"), (1, "Next chapter"), (3, "Next 3"), (10, "Next 10")];

impl Default for Prefs {
    fn default() -> Self {
        Self {
            name: String::new(),
            onboarded: false,
            app_theme: AppTheme::System,
            primary: 0xA8A4FF,
            secondary: 0xF7A8C4,
            font: 0,
            font_size: 20.,
            line_height: 1.65,
            width: 720.,
            page_theme: PageTheme::Auto,
            mode: ReadMode::Scroll,
            read_aloud: true,
            voice: tts::DEFAULT_VOICE,
            speed: 1.0,
            auto_continue: true,
            reduce_motion: false,
            languages: vec!["en".into()],
            translate_ahead: 3,
        }
    }
}

impl Prefs {
    pub fn load(lib: &Library) -> Self {
        let d = Self::default();
        let get = |k: &str| lib.setting(k);
        let num = |k: &str, d: f32| get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        let hex = |k: &str, d: u32| get(k).and_then(|v| u32::from_str_radix(&v, 16).ok()).unwrap_or(d);
        Self {
            name: get("name").unwrap_or_default(),
            onboarded: get("onboarded").is_some(),
            app_theme: match get("app_theme").as_deref() {
                Some("light") => AppTheme::Light,
                Some("dark") | Some("black") => AppTheme::Dark,
                _ => AppTheme::System,
            },
            primary: hex("primary", d.primary),
            secondary: hex("secondary", d.secondary),
            font: (num("font", 0.) as usize).min(FONTS.len() - 1),
            font_size: num("font_size", d.font_size).clamp(14., 34.),
            line_height: num("line_height", d.line_height),
            width: num("width", d.width),
            page_theme: match get("page_theme").as_deref() {
                Some("night") => PageTheme::Night,
                Some("black") => PageTheme::Black,
                Some("sepia") => PageTheme::Sepia,
                Some("paper") => PageTheme::Paper,
                _ => PageTheme::Auto,
            },
            mode: ReadMode::from_key(get("mode").as_deref()),
            read_aloud: get("read_aloud").as_deref() != Some("0"),
            voice: (num("voice", d.voice as f32) as i32).clamp(0, tts::VOICES.len() as i32 - 1),
            speed: num("speed", 1.0).clamp(0.5, 2.0),
            auto_continue: get("auto_continue").as_deref() != Some("0"),
            reduce_motion: get("reduce_motion").as_deref() == Some("1"),
            languages: Some(get("languages").unwrap_or_default().split(',').filter(|c| translate::lang(c).is_some()).map(String::from).collect::<Vec<_>>())
                .filter(|l| !l.is_empty())
                .unwrap_or(d.languages),
            translate_ahead: get("translate_ahead").and_then(|v| v.parse().ok()).filter(|n| AHEAD_CHOICES.iter().any(|(c, _)| c == n)).unwrap_or(d.translate_ahead),
        }
    }

    pub fn save(&self, lib: &Library) {
        let pairs = [
            ("name", self.name.clone()),
            (
                "app_theme",
                match self.app_theme {
                    AppTheme::System => "system",
                    AppTheme::Light => "light",
                    AppTheme::Dark => "dark",
                }
                .into(),
            ),
            ("primary", format!("{:06X}", self.primary)),
            ("secondary", format!("{:06X}", self.secondary)),
            ("font", self.font.to_string()),
            ("font_size", self.font_size.to_string()),
            ("line_height", self.line_height.to_string()),
            ("width", self.width.to_string()),
            (
                "page_theme",
                match self.page_theme {
                    PageTheme::Auto => "auto",
                    PageTheme::Night => "night",
                    PageTheme::Black => "black",
                    PageTheme::Sepia => "sepia",
                    PageTheme::Paper => "paper",
                }
                .into(),
            ),
            ("mode", self.mode.key().into()),
            ("read_aloud", if self.read_aloud { "1" } else { "0" }.into()),
            ("voice", self.voice.to_string()),
            ("speed", self.speed.to_string()),
            ("auto_continue", if self.auto_continue { "1" } else { "0" }.into()),
            ("reduce_motion", if self.reduce_motion { "1" } else { "0" }.into()),
            ("languages", self.languages.join(",")),
            ("translate_ahead", self.translate_ahead.to_string()),
        ];
        for (k, v) in pairs {
            let _ = lib.set_setting(k, &v);
        }
        if self.onboarded {
            let _ = lib.set_setting("onboarded", "1");
        }
    }

    pub fn font_family(&self) -> &'static str {
        FONTS[self.font].0
    }
}

/// Color roles for the whole UI (Material-style naming). Set as a GPUI global.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub dark: bool,
    /// Window background.
    pub bg: Hsla,
    /// Container (cards, bars).
    pub surface: Hsla,
    /// Container high (inputs, tonal buttons, tracks).
    pub surface_hi: Hsla,
    /// Container highest (hover on containers, skeletons).
    pub surface_top: Hsla,
    /// Outline variant (dividers, card borders).
    pub border: Hsla,
    /// Outline (input borders, unselected segmented outlines).
    pub outline: Hsla,
    pub text: Hsla,
    /// On-surface-variant.
    pub muted: Hsla,
    pub subtle: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub primary_container: Hsla,
    pub on_primary_container: Hsla,
    pub secondary: Hsla,
    pub secondary_container: Hsla,
    pub on_secondary_container: Hsla,
    pub tertiary_container: Hsla,
    pub on_tertiary_container: Hsla,
    pub danger_container: Hsla,
    pub on_danger_container: Hsla,
    /// Red text/icons on ordinary surfaces (errors).
    pub danger: Hsla,
    pub success_container: Hsla,
    pub on_success_container: Hsla,
    pub warning_container: Hsla,
    pub on_warning_container: Hsla,
    pub reduce_motion: bool,
    pub page_bg: Hsla,
    pub page_text: Hsla,
    pub page_muted: Hsla,
    pub page_dark: bool,
}

impl Global for Theme {}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn tone(h: f32, s: f32, l: f32) -> Hsla {
    hsla(h.rem_euclid(1.), s.clamp(0., 1.), l.clamp(0., 1.), 1.)
}

/// Tonal family from a seed: (accent, on_accent, container, on_container) for a theme.
fn family(seed: Hsla, dark: bool) -> (Hsla, Hsla, Hsla, Hsla) {
    let (h, s) = (seed.h, seed.s.clamp(0.35, 0.85));
    if dark {
        // Pastel accents on deep containers.
        (tone(h, s, 0.80), tone(h, s * 0.6, 0.18), tone(h, s * 0.35, 0.28), tone(h, s, 0.90))
    } else {
        // Bright hues (yellows, greens) can't carry white text; pick the readable on-color.
        let accent = tone(h, s * 0.55, 0.46);
        let (white, deep) = (tone(h, 0.2, 0.99), tone(h, s * 0.6, 0.10));
        let on = if contrast(white, accent) >= contrast(deep, accent) { white } else { deep };
        (accent, on, tone(h, s, 0.90), tone(h, s * 0.6, 0.20))
    }
}

pub fn resolve_dark(pref: AppTheme, system_dark: bool) -> bool {
    match pref {
        AppTheme::System => system_dark,
        AppTheme::Dark => true,
        AppTheme::Light => false,
    }
}

impl Theme {
    pub fn from_prefs(p: &Prefs, system_dark: bool) -> Self {
        let dark = resolve_dark(p.app_theme, system_dark);
        let seed = c(p.primary);
        let h = seed.h;
        // Neutrals carry a whisper of the primary hue.
        let n = |l: f32, s: f32| tone(h, s, l);
        let (bg, surface, surface_hi, surface_top, border, outline, text, muted, subtle) = if dark {
            (n(0.07, 0.18), n(0.105, 0.17), n(0.145, 0.15), n(0.185, 0.13), n(0.24, 0.11), n(0.47, 0.08), n(0.93, 0.18), n(0.76, 0.10), n(0.56, 0.07))
        } else {
            (n(0.98, 0.55), n(0.95, 0.42), n(0.925, 0.34), n(0.90, 0.28), n(0.84, 0.18), n(0.52, 0.07), n(0.12, 0.2), n(0.35, 0.1), n(0.55, 0.07))
        };
        let (primary, on_primary, primary_container, on_primary_container) = family(seed, dark);
        let (secondary, _, secondary_container, on_secondary_container) = family(c(p.secondary), dark);
        let mint = c(0x9FD9C2); // fixed mint tertiary (status: Complete, voices card)
        let (_, _, tertiary_container, on_tertiary_container) = family(mint, dark);
        let (danger, _, danger_container, on_danger_container) = family(c(0xE5484D), dark);
        let (_, _, success_container, on_success_container) = family(c(0x30A46C), dark);
        let (_, _, warning_container, on_warning_container) = family(c(0xE09B13), dark);

        let page = match (p.page_theme, dark) {
            (PageTheme::Auto, true) | (PageTheme::Night, _) => (n(0.085, 0.10), n(0.86, 0.06), n(0.62, 0.05), true),
            (PageTheme::Black, _) => (c(0x000000), c(0xD9D6D0), c(0x85858A), true),
            (PageTheme::Sepia, _) => (c(0xF4ECD8), c(0x433422), c(0x8B7860), false),
            (PageTheme::Auto, false) | (PageTheme::Paper, _) => (n(0.99, 0.2), n(0.14, 0.1), n(0.45, 0.05), false),
        };
        Self {
            dark,
            bg,
            surface,
            surface_hi,
            surface_top,
            border,
            outline,
            text,
            muted,
            subtle,
            primary,
            on_primary,
            primary_container,
            on_primary_container,
            secondary,
            secondary_container,
            on_secondary_container,
            tertiary_container,
            on_tertiary_container,
            danger_container,
            on_danger_container,
            danger,
            success_container,
            on_success_container,
            warning_container,
            on_warning_container,
            reduce_motion: p.reduce_motion,
            page_bg: page.0,
            page_text: page.1,
            page_muted: page.2,
            page_dark: page.3,
        }
    }

    /// The same theme re-based on the reading page colors, for controls drawn over the page.
    pub fn for_page(&self) -> Theme {
        let (bg, fg) = (self.page_bg, self.page_text);
        Theme {
            bg,
            surface: mix(bg, fg, 0.06),
            surface_hi: mix(bg, fg, 0.10),
            surface_top: mix(bg, fg, 0.14),
            border: mix(bg, fg, 0.14),
            outline: mix(bg, fg, 0.4),
            text: fg,
            muted: self.page_muted,
            subtle: mix(bg, fg, 0.35),
            dark: self.page_dark,
            ..*self
        }
    }

    /// Page swatch colors for the picker, resolved against the current app theme.
    pub fn page_swatch(&self, t: PageTheme, p: &Prefs) -> (Hsla, Hsla) {
        let th = Self::from_prefs(&Prefs { page_theme: t, ..p.clone() }, self.dark);
        (th.page_bg, th.page_text)
    }
}

/// `a` blended toward `b` by `f` (0..1), in RGB.
pub fn mix(a: Hsla, b: Hsla, f: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    Rgba { r: a.r + (b.r - a.r) * f, g: a.g + (b.g - a.g) * f, b: a.b + (b.b - a.b) * f, a: 1. }.into()
}

/// `color` at `alpha` opacity.
pub fn alpha(color: Hsla, a: f32) -> Hsla {
    hsla(color.h, color.s, color.l, a)
}

/// Deterministic pastel cover colors for a title, as (light, deep) for a two-tone cover.
pub fn cover_colors(seed: &str) -> (Hsla, Hsla) {
    let h = seed_hash(seed);
    let hue = (h % 360) as f32 / 360.;
    let hue2 = (hue + 0.06 + (h >> 9) as f32 % 8. / 100.).fract();
    (hsla(hue, 0.62, 0.80, 1.), hsla(hue2, 0.38, 0.30, 1.))
}

/// A book's cover colors (light, deep) and drawing (a path served by `Assets`), from its fandom's
/// art in the repo's covers/ folder; the same as mobile's `fandomCoverColors`.
pub fn fandom_cover(fandom: &str, title: &str) -> (Hsla, Hsla, &'static str) {
    let a = fander_core::covers::cover_art(fandom, title);
    let h = a.hue / 360.;
    (hsla(h, 0.62, 0.74 + a.shade * 0.07, 1.), hsla((h + 8. / 360.).fract(), 0.5, 0.22 + a.shade * 0.05, 1.), a.path)
}

/// Hue (0..1) for an AO3 rating, or a Wattpad "Mature" flag; None when unrated or unknown.
pub fn rating_hue(rating: &str) -> Option<f32> {
    Some(match rating.split(',').next().unwrap_or("").trim() {
        "General Audiences" | "General" => 0.36,
        "Teen And Up Audiences" | "Teen" => 0.12,
        "Mature" => 0.07,
        "Explicit" => 0.985,
        _ => return None,
    })
}

/// FNV-1a: stable per string on every platform (mobile's `coverColors` uses the same).
pub fn seed_hash(seed: &str) -> u32 {
    seed.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

/// Parses "#RRGGBB" / "RRGGBB".
pub fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok()).flatten()
}

/// WCAG contrast ratio between two colors.
fn contrast(a: Hsla, b: Hsla) -> f32 {
    let lum = |c: Hsla| {
        let c = c.to_rgb();
        let f = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#5e5ce6"), Some(0x5E5CE6));
        assert_eq!(parse_hex("12345"), None);
        assert_eq!(parse_hex("zzzzzz"), None);
        assert_eq!(cover_colors("abc").0, cover_colors("abc").0, "stable per title");
        assert_eq!(seed_hash("abc"), 0x1A47E90B, "FNV-1a, as mobile seedHash");
    }

    /// Every swatch, in both themes, keeps readable text on its roles.
    #[::core::prelude::v1::test]
    fn roles_keep_contrast() {
        for (hex, name) in SWATCHES {
            for (pref, label) in [(AppTheme::Dark, "dark"), (AppTheme::Light, "light")] {
                let t = Theme::from_prefs(&Prefs { primary: hex, secondary: hex, app_theme: pref, ..Prefs::default() }, false);
                assert!(contrast(t.text, t.bg) >= 7., "{name} {label} text");
                assert!(contrast(t.muted, t.surface) >= 4.5, "{name} {label} muted");
                assert!(contrast(t.on_primary, t.primary) >= 4.5, "{name} {label} on_primary {}", contrast(t.on_primary, t.primary));
                assert!(contrast(t.on_primary_container, t.primary_container) >= 4.5, "{name} {label} primary container");
                assert!(contrast(t.on_secondary_container, t.secondary_container) >= 4.5, "{name} {label} secondary container");
                assert!(contrast(t.page_text, t.page_bg) >= 7., "{name} {label} page");
            }
        }
    }
}
