//! User preferences (persisted in the library's settings table) and what is derived from them:
//! tonal color roles, light and dark, in one of six looks (shapes, type, edges).

use fander_core::library::Library;
use fander_core::{translate, tts};
use gpui::{BoxShadow, Global, Hsla, Pixels, Rgba, Styled, hsla, point, px, rgb};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppTheme {
    System,
    Light,
    Dark,
}

/// The visual style of the whole interface; the same names are stored on mobile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Material,
    Apple,
    Samsung,
    Minimal,
    Brutalist,
    Romantic,
}

/// (look, stored key, label, its own primary and secondary colors), in the picker's order.
pub const LOOKS: [(Look, &str, &str, u32, u32); 6] = [
    (Look::Material, "material", "Material", 0xA8A4FF, 0xF7A8C4),
    (Look::Apple, "apple", "Cupertino", 0x007AFF, 0x007AFF),
    (Look::Samsung, "samsung", "One", 0x0381FE, 0x387AFF),
    (Look::Minimal, "minimal", "Minimal", 0x1A1A1A, 0x1A1A1A),
    (Look::Brutalist, "brutalist", "Brutalist", 0x2B3BFF, 0xFFD60A),
    (Look::Romantic, "romantic", "Romantic", 0xD94F7A, 0xE8B4A0),
];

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

/// The colors a look offers; its own primary and secondary are among them.
pub fn swatches(look: Look) -> &'static [(u32, &'static str)] {
    match look {
        Look::Material => &SWATCHES,
        Look::Apple => &[(0x007AFF, "Blue"), (0x5856D6, "Indigo"), (0xAF52DE, "Purple"), (0xFF2D55, "Pink"), (0xFF3B30, "Red"), (0xFF9500, "Orange"), (0xFFCC00, "Yellow"), (0x34C759, "Green"), (0x30B0C7, "Teal"), (0x8E8E93, "Graphite")],
        Look::Samsung => &[(0x0381FE, "Blue"), (0x387AFF, "Cobalt"), (0x6C5CE7, "Violet"), (0xB15CD6, "Orchid"), (0xE5548B, "Pink"), (0xF0563D, "Coral"), (0xF59B23, "Amber"), (0x3DB46D, "Green"), (0x17A9A6, "Teal"), (0x6B7A90, "Slate")],
        Look::Minimal => &[(0x1A1A1A, "Ink"), (0x5B6472, "Slate"), (0x4A5D7E, "Navy"), (0x3E7180, "Petrol"), (0x3F6B5C, "Pine"), (0x6E7350, "Olive"), (0x8A6A4A, "Clay"), (0x9A5B4F, "Brick"), (0x8A4B64, "Plum"), (0x6A5A8C, "Iris")],
        Look::Brutalist => &[(0x2B3BFF, "Blue"), (0xFFD60A, "Yellow"), (0xFF3B1F, "Red"), (0xFF6AC1, "Pink"), (0x00C853, "Green"), (0xFF8A00, "Orange"), (0x8F3BFF, "Violet"), (0x00C2FF, "Cyan"), (0xC6FF00, "Lime"), (0x111111, "Black")],
        Look::Romantic => &[(0xD94F7A, "Rose"), (0xE8B4A0, "Rose gold"), (0xC2185B, "Raspberry"), (0xE88FA8, "Blush"), (0xB565A7, "Orchid"), (0x9B6FC0, "Wisteria"), (0xC98A3D, "Antique gold"), (0xD9735B, "Apricot"), (0x8FA67A, "Sage"), (0x6F8FBF, "Dusk")],
    }
}

/// Where a look's color is stored: Material's under the plain name, as before there were looks.
fn color_key(name: &str, look: Look) -> String {
    match LOOKS[look as usize] {
        (Look::Material, ..) => name.into(),
        (_, key, ..) => format!("{name}_{key}"),
    }
}

#[derive(Clone, Debug)]
pub struct Prefs {
    pub name: String,
    pub onboarded: bool,
    pub look: Look,
    pub app_theme: AppTheme,
    /// The current look's colors.
    pub primary: u32,
    pub secondary: u32,
    /// (primary, secondary) last used in each of `LOOKS`; the current look's are the two above.
    look_colors: [(u32, u32); LOOKS.len()],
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
            look: Look::Material,
            app_theme: AppTheme::System,
            primary: 0xA8A4FF,
            secondary: 0xF7A8C4,
            look_colors: LOOKS.map(|l| (l.3, l.4)),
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
        let look = LOOKS.iter().find(|l| Some(l.1) == get("look").as_deref()).map_or(d.look, |l| l.0);
        let look_colors = LOOKS.map(|l| (hex(&color_key("primary", l.0), l.3), hex(&color_key("secondary", l.0), l.4)));
        let (primary, secondary) = look_colors[look as usize];
        Self {
            name: get("name").unwrap_or_default(),
            onboarded: get("onboarded").is_some(),
            look,
            app_theme: match get("app_theme").as_deref() {
                Some("light") => AppTheme::Light,
                Some("dark") | Some("black") => AppTheme::Dark,
                _ => AppTheme::System,
            },
            primary,
            secondary,
            look_colors,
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
            ("look", LOOKS[self.look as usize].1.into()),
            (
                "app_theme",
                match self.app_theme {
                    AppTheme::System => "system",
                    AppTheme::Light => "light",
                    AppTheme::Dark => "dark",
                }
                .into(),
            ),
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
        for (look, ..) in LOOKS {
            let (primary, secondary) = self.colors_of(look);
            let _ = lib.set_setting(&color_key("primary", look), &format!("{primary:06X}"));
            let _ = lib.set_setting(&color_key("secondary", look), &format!("{secondary:06X}"));
        }
        if self.onboarded {
            let _ = lib.set_setting("onboarded", "1");
        }
    }

    fn colors_of(&self, look: Look) -> (u32, u32) {
        if look == self.look { (self.primary, self.secondary) } else { self.look_colors[look as usize] }
    }

    /// Switches to `look` and the colors last picked in it, keeping the current look's for later.
    pub fn set_look(&mut self, look: Look) {
        self.look_colors[self.look as usize] = (self.primary, self.secondary);
        (self.primary, self.secondary) = self.look_colors[look as usize];
        self.look = look;
    }

    pub fn font_family(&self) -> &'static str {
        FONTS[self.font].0
    }
}

/// Color roles for the whole UI (Material-style naming). Set as a GPUI global.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub look: Look,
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

/// `seed` made darker (on light) or lighter (on dark) until it reads as text on `bg`.
fn legible(seed: Hsla, bg: Hsla) -> Hsla {
    let step = if contrast(bg, gpui::black()) > contrast(bg, gpui::white()) { -0.01 } else { 0.01 };
    let mut c = seed;
    while contrast(c, bg) < 4.6 && (0. ..=1.).contains(&c.l) {
        c.l += step;
    }
    tone(c.h, c.s, c.l)
}

/// Black or white, whichever reads better on `bg`.
pub fn ink_on(bg: Hsla) -> Hsla {
    if contrast(gpui::white(), bg) >= 4.5 { gpui::white() } else { gpui::black() }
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
        // How much of the primary hue the neutrals carry: a whisper, more in Romantic, none in the plain looks.
        let tint = match p.look {
            Look::Material => 1.,
            Look::Romantic => 1.6,
            _ => 0.,
        };
        let n = |l: f32, s: f32| tone(h, s * tint, l);
        let [bg, surface, surface_hi, surface_top, border, outline, text, muted, subtle] = match (p.look, dark) {
            (Look::Material, true) => [n(0.07, 0.18), n(0.105, 0.17), n(0.145, 0.15), n(0.185, 0.13), n(0.24, 0.11), n(0.47, 0.08), n(0.93, 0.18), n(0.76, 0.10), n(0.56, 0.07)],
            (Look::Material, false) => [n(0.98, 0.55), n(0.95, 0.42), n(0.925, 0.34), n(0.90, 0.28), n(0.84, 0.18), n(0.52, 0.07), n(0.12, 0.2), n(0.35, 0.1), n(0.55, 0.07)],
            (Look::Apple, true) => [0x000000, 0x1C1C1E, 0x2C2C2E, 0x3A3A3C, 0x38383A, 0x7C7C80, 0xF5F5F7, 0xAEAEB2, 0x8E8E93].map(c),
            (Look::Apple, false) => [0xF2F2F7, 0xFFFFFF, 0xE9E9EF, 0xDCDCE2, 0xDEDEE3, 0x8E8E93, 0x1C1C1E, 0x5F5F66, 0x8A8A8F].map(c),
            (Look::Samsung, true) => [0x000000, 0x17171A, 0x252529, 0x34343A, 0x2E2E33, 0x77777D, 0xFAFAFA, 0xB0B0B6, 0x85858B].map(c),
            (Look::Samsung, false) => [0xF1F1F3, 0xFCFCFD, 0xEBEBEF, 0xDFDFE4, 0xE3E3E7, 0x8B8B90, 0x101012, 0x5C5C61, 0x8C8C91].map(c),
            (Look::Minimal, true) => [0x0C0C0C, 0x0C0C0C, 0x1A1A1A, 0x262626, 0x2A2A2A, 0x707070, 0xF2F2F2, 0xA6A6A6, 0x757575].map(c),
            (Look::Minimal, false) => [0xFFFFFF, 0xFFFFFF, 0xF4F4F4, 0xEAEAEA, 0xE4E4E4, 0x8F8F8F, 0x111111, 0x5C5C5C, 0x8C8C8C].map(c),
            (Look::Brutalist, true) => [0x0A0A0A, 0x161616, 0x262626, 0x3A3A3A, 0xF2F2F2, 0xF2F2F2, 0xFFFFFF, 0xC4C4C4, 0x8C8C8C].map(c),
            (Look::Brutalist, false) => [0xEFEFEF, 0xFFFFFF, 0xE4E4E4, 0xD0D0D0, 0x111111, 0x111111, 0x000000, 0x3D3D3D, 0x6B6B6B].map(c),
            (Look::Romantic, true) => [n(0.075, 0.24), n(0.115, 0.21), n(0.155, 0.19), n(0.20, 0.16), n(0.27, 0.15), n(0.50, 0.10), n(0.93, 0.19), n(0.77, 0.12), n(0.57, 0.09)],
            (Look::Romantic, false) => [n(0.955, 0.40), n(0.99, 0.44), n(0.925, 0.31), n(0.89, 0.26), n(0.86, 0.26), n(0.55, 0.12), n(0.15, 0.22), n(0.34, 0.12), n(0.52, 0.09)],
        };
        // Accent families: soft tonal pairs, or each look's own way with a full-strength color.
        let family = |seed: Hsla| match p.look {
            Look::Material => family(seed, dark),
            // Material's soft containers with a richer accent.
            Look::Romantic => {
                let accent = legible(seed, surface_hi);
                let (_, _, container, on) = family(seed, dark);
                (accent, ink_on(accent), container, on)
            }
            // Black turns white in dark mode, like the outlines.
            Look::Brutalist if seed.s < 0.08 => (text, ink_on(text), text, ink_on(text)),
            Look::Brutalist => (legible(seed, surface_hi), ink_on(legible(seed, surface_hi)), seed, ink_on(seed)),
            _ => {
                // A grey seed means "no color": the text's own black or white.
                let accent = if seed.s < 0.08 { text } else { legible(seed, surface_hi) };
                let container = mix(surface, accent, if dark { 0.22 } else { 0.12 });
                (accent, ink_on(accent), container, legible(accent, container))
            }
        };
        let (primary, on_primary, primary_container, on_primary_container) = family(seed);
        let (secondary, _, secondary_container, on_secondary_container) = family(c(p.secondary));
        // The highlighted sentence uses it over the page, so it stays the pure color.
        let secondary = if p.look == Look::Brutalist { c(p.secondary) } else { secondary };
        let mint = c(0x9FD9C2); // fixed mint tertiary (status: Complete, voices card)
        let (_, _, tertiary_container, on_tertiary_container) = family(mint);
        let (danger, _, danger_container, on_danger_container) = family(c(0xE5484D));
        let (_, _, success_container, on_success_container) = family(c(0x30A46C));
        let (_, _, warning_container, on_warning_container) = family(c(0xE09B13));

        let page = match (p.page_theme, dark) {
            (PageTheme::Auto, true) | (PageTheme::Night, _) => (n(0.085, 0.10), n(0.86, 0.06), n(0.62, 0.05), true),
            (PageTheme::Black, _) => (c(0x000000), c(0xD9D6D0), c(0x85858A), true),
            (PageTheme::Sepia, _) => (c(0xF4ECD8), c(0x433422), c(0x8B7860), false),
            (PageTheme::Auto, false) | (PageTheme::Paper, _) => (n(0.99, 0.2), n(0.14, 0.1), n(0.45, 0.05), false),
        };
        Self {
            look: p.look,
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

    /// Corner radius of a container that is `r` in Material.
    pub fn r(&self, r: f32) -> Pixels {
        px(match self.look {
            Look::Material => r,
            Look::Apple => r * 0.75,
            Look::Samsung => r * if r >= 16. { 1.3 } else { 1. },
            Look::Minimal => (r * 0.4).min(8.),
            Look::Brutalist => 0.,
            Look::Romantic => r * 1.2,
        })
    }

    /// Corner radius of controls: buttons, chips, search boxes, navigation.
    pub fn ctl(&self) -> Pixels {
        px(match self.look {
            Look::Material | Look::Samsung | Look::Romantic => 9999.,
            Look::Apple => 10.,
            Look::Minimal => 6.,
            Look::Brutalist => 0.,
        })
    }

    /// Corner radius of round things: avatars, switches, progress bars.
    pub fn full(&self) -> Pixels {
        px(if self.look == Look::Brutalist { 0. } else { 9999. })
    }

    pub fn ui_font(&self) -> &'static str {
        match self.look {
            Look::Apple => "Inter",
            Look::Brutalist => "Space Grotesk",
            _ => "Figtree",
        }
    }

    /// Page titles and section headings.
    pub fn head_font(&self) -> &'static str {
        if self.look == Look::Romantic { "Crimson Text" } else { self.ui_font() }
    }

    /// Story titles.
    pub fn title_font(&self) -> &'static str {
        match self.look {
            Look::Minimal | Look::Brutalist => self.ui_font(),
            Look::Romantic => "Crimson Text",
            _ => "PT Serif",
        }
    }

    /// A card's border at rest: (width, color). Material and Samsung cards have none, but a
    /// clickable one keeps the room for its hover border.
    pub fn edge(&self) -> (Pixels, Hsla) {
        match self.look {
            Look::Material | Look::Samsung => (px(2.), gpui::transparent_black()),
            Look::Brutalist => (px(2.), self.outline),
            _ => (px(1.), self.border),
        }
    }

    /// A clickable card's border under the pointer.
    pub fn edge_hover(&self) -> Hsla {
        if self.look == Look::Brutalist { self.primary } else { self.outline }
    }

    /// Brutalist's shadow: a solid copy, `by` px down and right.
    pub fn hard_shadow(&self, by: f32) -> Vec<BoxShadow> {
        // Not 0: gpui's shadow shader divides by the blur.
        vec![BoxShadow { color: self.outline, offset: point(px(by), px(by)), blur_radius: px(0.5), spread_radius: px(0.) }]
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

/// How the looks draw edges and depth.
pub trait Looks: Styled {
    /// A panel floating over the page (dialog, sheet, toast).
    fn raised(self, t: &Theme) -> Self {
        match t.look {
            Look::Brutalist => self.border_2().border_color(t.outline).shadow(t.hard_shadow(6.)),
            Look::Minimal | Look::Apple => self.border_1().border_color(t.border).shadow_lg(),
            _ => self.shadow_lg(),
        }
    }

    /// Brutalist outlines every filled block; the other looks leave it alone.
    fn outlined(self, t: &Theme) -> Self {
        if t.look == Look::Brutalist { self.border_2().border_color(t.outline) } else { self }
    }
}

impl<E: Styled> Looks for E {}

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

    /// Every color a look offers, in both themes, keeps readable text on its roles.
    #[::core::prelude::v1::test]
    fn roles_keep_contrast() {
        for (look, _, name, ..) in LOOKS {
            for &(hex, _) in swatches(look) {
                for (pref, label) in [(AppTheme::Dark, "dark"), (AppTheme::Light, "light")] {
                    let t = Theme::from_prefs(&Prefs { look, primary: hex, secondary: hex, app_theme: pref, ..Prefs::default() }, false);
                    let at = |role: &str| format!("{name} {hex:06X} {label} {role}");
                    assert!(contrast(t.text, t.bg) >= 7., "{}", at("text"));
                    assert!(contrast(t.muted, t.surface) >= 4.5, "{}", at("muted"));
                    assert!(contrast(t.on_primary, t.primary) >= 4.5, "{}", at("on_primary"));
                    assert!(contrast(t.on_primary_container, t.primary_container) >= 4.5, "{}", at("primary container"));
                    assert!(contrast(t.on_secondary_container, t.secondary_container) >= 4.5, "{}", at("secondary container"));
                    assert!(contrast(t.on_danger_container, t.danger_container) >= 4.5, "{}", at("danger container"));
                    assert!(contrast(t.page_text, t.page_bg) >= 7., "{}", at("page"));
                }
            }
        }
    }

    #[::core::prelude::v1::test]
    fn look_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("fander-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lib = Library::open(&dir.join("library.db"), dir.join("books")).unwrap();
        assert_eq!(Prefs::load(&lib).look, Look::Material, "nothing stored yet");
        let mut p = Prefs::default();
        p.set_look(Look::Brutalist);
        p.save(&lib);
        assert_eq!((p.primary, p.secondary), (0x2B3BFF, 0xFFD60A), "its own colors at first");
        p.primary = 0xFF3B1F;
        p.set_look(Look::Material);
        p.primary = 0xF5D98B;
        p.save(&lib);
        let mut back = Prefs::load(&lib);
        assert_eq!((back.look, back.primary, back.secondary), (Look::Material, 0xF5D98B, 0xF7A8C4));
        back.set_look(Look::Brutalist);
        assert_eq!((back.primary, back.secondary), (0xFF3B1F, 0xFFD60A), "each look keeps the colors picked in it");
        for (i, (look, _, name, primary, secondary)) in LOOKS.into_iter().enumerate() {
            assert_eq!(look as usize, i, "LOOKS is in the enum's order");
            assert!([primary, secondary].iter().all(|c| swatches(look).iter().any(|s| s.0 == *c)), "{name} offers its own colors");
        }
        drop(lib);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
