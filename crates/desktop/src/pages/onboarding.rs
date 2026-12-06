//! First-run onboarding: what Fander does (shown, not listed), name, colors, reading
//! style, and the voice download before the user is inside a story.

use crate::assets::icon;
use crate::input::{Submit, TextInput};
use crate::theme::{AppTheme, FONTS, PAGE_THEMES, SWATCHES, Theme, alpha};
use crate::widgets::*;
use crate::{Fander, Page};
use fander_core::tts;
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::rc::Rc;
use std::time::Duration;

const STEPS: usize = 6;

pub struct OnboardingState {
    pub step: usize,
    pub name: Entity<TextInput>,
}

impl OnboardingState {
    pub fn new(cx: &mut Context<Fander>) -> Self {
        let name = cx.new(|cx| TextInput::new("Your name", cx).leading(icon::USER));
        cx.subscribe(&name, |this, _, _: &Submit, cx| this.onboarding_next(cx)).detach();
        Self { step: 0, name }
    }
}

const DEMO: [&str; 3] = [
    "The rain had stopped by the time she reached the tower.",
    "For once the whole village was quiet enough to hear the sea.",
    "She opened the letter, and read it twice.",
];

impl Fander {
    fn onboarding_next(&mut self, cx: &mut Context<Self>) {
        if self.onboarding.step == 1 {
            let name = self.onboarding.name.read(cx).text().trim().to_string();
            self.update_prefs(cx, |p| p.name = name.clone());
            self.settings.name.update(cx, |i, cx| i.set_text(name, cx));
        }
        if self.onboarding.step + 1 >= STEPS {
            self.update_prefs(cx, |p| p.onboarded = true);
            let page = if self.books.is_empty() { Page::Download } else { Page::Library };
            return self.go(page, cx);
        }
        self.onboarding.step += 1;
        cx.notify();
    }

    fn onboarding_back(&mut self, cx: &mut Context<Self>) {
        self.onboarding.step = self.onboarding.step.saturating_sub(1);
        cx.notify();
    }

    pub(crate) fn render_onboarding(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let step = self.onboarding.step;
        let (title, subtitle, content, next_label): (&str, String, AnyElement, &str) = match step {
            0 => (
                "Your fanfic, read to you",
                "Paste a link from AO3 or FanFiction.net, read it in a calm reader, or let a natural voice read it aloud. Everything stays on this computer.".into(),
                self.ob_welcome(&t).into_any_element(),
                "Get started",
            ),
            1 => (
                "What should we call you?",
                "Just for the greeting. It never leaves this computer.".into(),
                div().child(self.onboarding.name.clone()).into_any_element(),
                "Continue",
            ),
            2 => ("Make it yours", "Pick two colors and a theme. You can change them any time in Settings.".into(), self.ob_colors(&t, cx).into_any_element(), "Continue"),
            3 => ("How do you like to read?", "Font, page color and layout. The preview updates as you choose.".into(), self.ob_reading(&t, cx).into_any_element(), "Continue"),
            4 => (
                "Get the voices ready",
                "54 natural voices that run on your computer, no internet needed afterwards. Download them now so they're ready when you open a story.".into(),
                self.ob_voice(&t, cx).into_any_element(),
                "Continue",
            ),
            _ => (
                "You're all set",
                if self.prefs.name.is_empty() { "Let's add your first story.".into() } else { format!("Enjoy your stories, {}.", self.prefs.name) },
                div().flex().py_2().child(icon(icon::MARK, 64., t.primary)).into_any_element(),
                if self.books.is_empty() { "Add my first story" } else { "Open my library" },
            ),
        };

        // Step indicator: one segment per step, filled up to here.
        let steps = div().flex().gap_1().w(px(180.)).children((0..STEPS).map(|i| {
            div().flex_1().h(px(4.)).rounded_full().bg(if i <= step { t.primary } else { t.surface_top })
        }));

        let page = div()
            .w(px(600.))
            .flex()
            .flex_col()
            .gap_6()
            .child(div().flex().flex_col().gap_3().child(div().text_size(px(36.)).font_weight(FontWeight::BOLD).line_height(relative(1.1)).child(title)).child(
                div().text_size(px(16.)).line_height(relative(1.5)).text_color(t.muted).child(subtitle),
            ))
            .child(content);

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_10()
                    .pt_8()
                    .child(div().flex().items_center().gap_3().child(icon(icon::MARK, 28., t.primary)).child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child("Fander")))
                    .child(steps),
            )
            .child(div().flex_1().min_h_0().flex().items_center().justify_center().child(arrive(page, ("ob-step", step), &t)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_10()
                    .pb_8()
                    .when(step > 0, |d| d.child(text_button("ob-back", Some(icon::BACK), "Back", &t).on_click(cx.listener(|this, _, _, cx| this.onboarding_back(cx)))))
                    .child(div().flex_1())
                    .when(step == 1 || step == 4, |d| {
                        d.child(text_button("ob-skip", None, "Skip for now", &t).on_click(cx.listener(|this, _, _, cx| {
                            this.onboarding.step += 1;
                            cx.notify();
                        })))
                    })
                    .child(filled_button("ob-next", None, next_label, &t).on_click(cx.listener(|this, _, _, cx| this.onboarding_next(cx)))),
            )
    }

    /// A live miniature of the product: a page whose highlight steps from sentence to
    /// sentence while the voice chip's waveform moves.
    fn ob_welcome(&self, t: &Theme) -> impl IntoElement {
        let page = t.for_page();
        let mark = alpha(t.secondary, 0.35);
        let still = t.reduce_motion;
        let sentence_run = move |active: usize| {
            let text = DEMO.join(" ");
            let mut start = 0;
            let mut runs = vec![];
            for (i, s) in DEMO.iter().enumerate() {
                if i == active {
                    runs.push((start..start + s.len(), HighlightStyle { background_color: Some(mark), ..Default::default() }));
                }
                start += s.len() + 1;
            }
            StyledText::new(text).with_highlights(runs)
        };
        let text = div().font_family("PT Serif").text_size(px(19.)).line_height(relative(1.7)).text_color(page.text);
        let text = if still {
            text.child(sentence_run(0)).into_any_element()
        } else {
            text.with_animation("ob-demo", Animation::new(Duration::from_millis(5400)).repeat(), move |d, p| {
                d.child(sentence_run(((p * 3.) as usize).min(2)))
            })
            .into_any_element()
        };
        let (name, desc) = tts::voice_label(self.prefs.voice);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .p_6()
            .rounded(px(24.))
            .bg(page.bg)
            .border_1()
            .border_color(page.border)
            .child(text)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_2()
                    .pr_4()
                    .rounded_full()
                    .bg(t.secondary_container)
                    .text_color(t.on_secondary_container)
                    .child(div().size(px(32.)).rounded_full().flex().items_center().justify_center().bg(t.primary).child(icon(icon::PAUSE, 14., t.on_primary)))
                    .child(waveform("ob-wave", true, t.on_secondary_container, t))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(format!("{name} · {desc}")))
                    .child(div().flex_1())
                    .child(div().text_size(px(12.)).child("Offline voice")),
            )
    }

    fn ob_colors(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.prefs;
        let swatches = |which: u8, current: u32, cx: &mut Context<Self>| {
            div().flex().flex_wrap().gap_2().children(SWATCHES.iter().map(|(hex, _)| {
                let hex = *hex;
                swatch(SharedString::from(format!("ob-sw-{which}-{hex:06X}")), rgb(hex).into(), current == hex, t).on_click(cx.listener(move |this, _, _, cx| {
                    this.update_prefs(cx, |p| if which == 0 { p.primary = hex } else { p.secondary = hex });
                    this.settings.sync_colors(&this.prefs, cx);
                }))
            }))
        };
        let weak = cx.entity().downgrade();
        let theme_opt = |label: &'static str, v: AppTheme| -> (SharedString, bool, Handler) {
            let weak = weak.clone();
            (
                label.into(),
                p.app_theme == v,
                Rc::new(move |_, cx| {
                    weak.update(cx, |this, cx| this.update_prefs(cx, |p| p.app_theme = v)).ok();
                }),
            )
        };
        card(t)
            .p_6()
            .flex()
            .flex_col()
            .gap_5()
            .child(div().flex().flex_col().gap_3().child(group_label("Primary color", t)).child(swatches(0, p.primary, cx)))
            .child(div().flex().flex_col().gap_3().child(group_label("Secondary color", t)).child(swatches(1, p.secondary, cx)))
            .child(
                div().flex().items_center().justify_between().child(group_label("Theme", t)).child(segmented(
                    "ob-theme",
                    vec![theme_opt("System", AppTheme::System), theme_opt("Light", AppTheme::Light), theme_opt("Dark", AppTheme::Dark)],
                    t,
                )),
            )
            .child(div().h(px(1.)).bg(t.border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(filled_button("ob-demo1", Some(icon::PLAY), "Resume", t))
                    .child(tonal_button("ob-demo2", None, "Tonal", t))
                    .child(badge("Complete", t.tertiary_container, t.on_tertiary_container))
                    .child(div().flex_1())
                    .child(switch("ob-demo3", true, t)),
            )
    }

    fn ob_reading(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.prefs;
        let page = t.for_page();
        let fonts = div().flex().gap_2().children(FONTS.iter().enumerate().map(|(i, (family, label))| {
            let sel = p.font == i;
            div()
                .id(("ob-font", i))
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .py_3()
                .rounded(px(16.))
                .border_1()
                .border_color(if sel { t.primary } else { t.border })
                .when(sel, |d| d.bg(t.secondary_container).text_color(t.on_secondary_container))
                .cursor_pointer()
                .child(div().font_family(*family).text_size(px(24.)).child("Aa"))
                .child(div().text_size(px(12.)).child(*label))
                .on_click(cx.listener(move |this, _, _, cx| this.update_prefs(cx, |p| p.font = i)))
        }));
        let themes = div().flex().gap_2().children(PAGE_THEMES.iter().map(|(pt, label)| {
            let (bg, fg) = t.page_swatch(*pt, p);
            let (sel, pt) = (p.page_theme == *pt, *pt);
            div()
                .id(SharedString::from(format!("ob-pt-{label}")))
                .flex_1()
                .h(px(44.))
                .rounded(px(12.))
                .flex()
                .items_center()
                .justify_center()
                .gap_1()
                .bg(bg)
                .text_color(fg)
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .border_2()
                .border_color(if sel { t.primary } else { t.border })
                .cursor_pointer()
                .when(sel, |d| d.child(icon(icon::CHECK, 14., fg)))
                .child(*label)
                .on_click(cx.listener(move |this, _, _, cx| this.update_prefs(cx, |p| p.page_theme = pt)))
        }));
        let preview = div()
            .p_5()
            .rounded(px(16.))
            .bg(page.bg)
            .border_1()
            .border_color(page.border)
            .text_color(page.text)
            .font_family(p.font_family())
            .text_size(px(18.))
            .line_height(relative(1.65))
            .child(DEMO[..2].join(" "));
        card(t).p_6().flex().flex_col().gap_4().child(fonts).child(themes).child(preview)
    }

    fn ob_voice(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let installing = *self.installing.lock().unwrap();
        let installed = tts::model_installed();
        let (name, desc) = tts::voice_label(self.prefs.voice);
        card(t)
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(icon(icon::HEADPHONES, 26., t.primary))
                    .child(
                        div()
                            .flex_1()
                            .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child("Kokoro voices"))
                            .child(div().text_size(px(13.)).text_color(t.muted).child(format!("Starts with {name} ({desc}). About 130 MB, downloaded once."))),
                    ),
            )
            .child(match (installed, installing) {
                (true, _) => div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(t.primary)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon(icon::DONE, 20., t.primary))
                    .child("Installed and ready")
                    .into_any_element(),
                (false, Some(pct)) => div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_size(px(13.)).text_color(t.muted).child(format!("Downloading… {pct}% · you can continue, it keeps going in the background")))
                    .child(if pct == 0 { progress_indeterminate("ob-dl-ind", t).into_any_element() } else { progress_bar(pct as f32 / 100., t.primary, t.surface_top, 4.).into_any_element() })
                    .into_any_element(),
                (false, None) => div()
                    .flex()
                    .child(tonal_button("ob-dl", Some(icon::DOWNLOAD), "Download voices", t).on_click(cx.listener(|this, _, _, cx| this.install_model(cx))))
                    .into_any_element(),
            })
    }
}
