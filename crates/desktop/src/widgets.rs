//! Reusable Material-style building blocks with their motion: buttons, FAB, nav items,
//! chips, segmented buttons, slider, switch, progress, skeletons, spinner, waveform, covers, scrollbars.

use crate::assets::icon as ic;
use crate::theme::{Theme, alpha, fandom_cover, mix, seed_hash};
use fander_core::book::Style;
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

pub type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Emphasized deceleration: fast start, long gentle settle.
pub fn ease_out(t: f32) -> f32 {
    1. - (1. - t).powi(4)
}

pub fn icon(path: &'static str, size: f32, color: Hsla) -> Svg {
    svg().path(path).size(px(size)).flex_none().text_color(color)
}

/// Arrival: fades in and rises a few pixels (fade only with reduce-motion). Use a stable `id`
/// per arrival; changing the id replays it.
pub fn arrive<E: IntoElement + Styled + 'static>(el: E, id: impl Into<ElementId>, t: &Theme) -> AnimationElement<E> {
    let rise = if t.reduce_motion { 0. } else { 10. };
    el.with_animation(id, Animation::new(Duration::from_millis(320)).with_easing(ease_out), move |d, p| {
        d.opacity(p).relative().top(px(rise * (1. - p)))
    })
}

fn base_button(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(40.))
        .px_5()
        .rounded_full()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
}

/// The screen's main action.
pub fn filled_button(id: impl Into<ElementId>, ic: Option<&'static str>, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    let hover = mix(t.primary, t.on_primary, 0.1);
    base_button(id)
        .bg(t.primary)
        .text_color(t.on_primary)
        .hover(move |s| s.bg(hover))
        .when_some(ic, |d, ic| d.pl_4().child(icon(ic, 18., t.on_primary)))
        .child(label.into())
}

/// Secondary emphasis, in the secondary container tone.
pub fn tonal_button(id: impl Into<ElementId>, ic: Option<&'static str>, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    let hover = mix(t.secondary_container, t.on_secondary_container, 0.08);
    base_button(id)
        .bg(t.secondary_container)
        .text_color(t.on_secondary_container)
        .hover(move |s| s.bg(hover))
        .when_some(ic, |d, ic| d.pl_4().child(icon(ic, 18., t.on_secondary_container)))
        .child(label.into())
}

pub fn outlined_button(id: impl Into<ElementId>, ic: Option<&'static str>, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    let hover = alpha(t.primary, 0.08);
    base_button(id)
        .border_1()
        .border_color(t.outline)
        .text_color(t.primary)
        .hover(move |s| s.bg(hover))
        .when_some(ic, |d, ic| d.pl_4().child(icon(ic, 18., t.primary)))
        .child(label.into())
}

pub fn text_button(id: impl Into<ElementId>, ic: Option<&'static str>, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    let hover = alpha(t.primary, 0.08);
    base_button(id)
        .px_3()
        .text_color(t.primary)
        .hover(move |s| s.bg(hover))
        .when_some(ic, |d, ic| d.child(icon(ic, 18., t.primary)))
        .child(label.into())
}

/// Round icon-only button with a state layer on hover.
pub fn icon_button(id: impl Into<ElementId>, ic: &'static str, t: &Theme) -> Stateful<Div> {
    let hover = alpha(t.text, 0.08);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(40.))
        .rounded_full()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(ic, 20., t.muted))
}

/// Navigation drawer destination: pill indicator and filled icon when selected.
pub fn nav_item(id: &'static str, ic: &'static str, ic_selected: &'static str, label: &'static str, selected: bool, t: &Theme) -> Stateful<Div> {
    let hover = alpha(t.text, 0.06);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .h(px(48.))
        .px_4()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(14.))
        .font_weight(if selected { FontWeight::BOLD } else { FontWeight::MEDIUM })
        .map(|d| {
            if selected {
                d.bg(t.secondary_container).text_color(t.on_secondary_container)
            } else {
                d.text_color(t.muted).hover(move |s| s.bg(hover))
            }
        })
        .child(icon(if selected { ic_selected } else { ic }, 22., if selected { t.on_secondary_container } else { t.muted }))
        .child(label)
}

/// Tag chip: quiet, filled.
pub fn chip(text: impl Into<SharedString>, t: &Theme) -> Div {
    div()
        .flex_none()
        .px(px(10.))
        .h(px(24.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .bg(t.surface_hi)
        .text_color(t.muted)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// Chip that turns a choice on or off; on, it fills with the secondary container and a check.
pub fn toggle_chip(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool, t: &Theme) -> Stateful<Div> {
    let hover = alpha(t.text, 0.06);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_1()
        .h(px(36.))
        .px_4()
        .rounded_full()
        .border_1()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .map(|d| {
            if on {
                d.bg(t.secondary_container).border_color(t.secondary_container).text_color(t.on_secondary_container).child(icon(
                    crate::assets::icon::CHECK,
                    16.,
                    t.on_secondary_container,
                ))
            } else {
                d.border_color(t.outline).text_color(t.text).hover(move |s| s.bg(hover))
            }
        })
        .child(label.into())
}

/// Status label in a tonal container pair.
pub fn badge(text: impl Into<SharedString>, container: Hsla, on: Hsla) -> Div {
    div()
        .flex_none()
        .px(px(10.))
        .h(px(24.))
        .flex()
        .items_center()
        .rounded_full()
        .bg(container)
        .text_color(on)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub fn progress_bar(fraction: f32, color: Hsla, track: Hsla, height: f32) -> Div {
    div()
        .w_full()
        .h(px(height))
        .rounded_full()
        .bg(track)
        .overflow_hidden()
        .child(div().h_full().rounded_full().bg(color).w(relative(fraction.clamp(0., 1.))))
}

/// Linear progress with no known end: a segment that keeps sweeping across the track.
/// With reduce-motion the whole bar breathes in place instead of moving.
pub fn progress_indeterminate(id: impl Into<ElementId>, t: &Theme) -> AnyElement {
    let color = t.primary;
    let track = div().relative().w_full().h(px(4.)).rounded_full().bg(t.surface_top).overflow_hidden();
    if t.reduce_motion {
        return track
            .child(div().size_full().rounded_full().bg(color).with_animation(
                id,
                Animation::new(Duration::from_millis(1400)).repeat().with_easing(bounce(ease_in_out)),
                |d, p| d.opacity(0.3 + 0.7 * p),
            ))
            .into_any_element();
    }
    track
        .child(div().absolute().top_0().bottom_0().w(relative(0.36)).rounded_full().bg(color).with_animation(
            id,
            Animation::new(Duration::from_millis(1400)).repeat().with_easing(ease_in_out),
            |d, p| d.left(relative(p * 1.36 - 0.36)),
        ))
        .into_any_element()
}

/// Circular indeterminate spinner. With reduce-motion it holds still and breathes instead.
pub fn spinner(id: impl Into<ElementId>, size: f32, color: Hsla, t: &Theme) -> AnyElement {
    let arc = icon(crate::assets::icon::SPINNER, size, color);
    if t.reduce_motion {
        return arc
            .with_animation(id, Animation::new(Duration::from_millis(1200)).repeat().with_easing(bounce(ease_in_out)), |s, p| s.opacity(0.35 + 0.65 * p))
            .into_any_element();
    }
    arc.with_animation(id, Animation::new(Duration::from_millis(900)).repeat(), |s, p| s.with_transformation(Transformation::rotate(percentage(p))))
        .into_any_element()
}

/// Placeholder block that breathes while content loads (static with reduce-motion).
pub fn skeleton(id: impl Into<ElementId>, w: Length, h: f32, radius: f32, t: &Theme) -> AnyElement {
    let block = div().w(w).h(px(h)).flex_none().rounded(px(radius)).bg(t.surface_top);
    if t.reduce_motion {
        return block.into_any_element();
    }
    block
        .with_animation(id, Animation::new(Duration::from_millis(1300)).repeat().with_easing(bounce(ease_in_out)), |d, p| {
            d.opacity(0.45 + 0.55 * p)
        })
        .into_any_element()
}

/// Voice activity: four bars that move while the voice speaks, resting flat otherwise.
pub fn waveform(id: &'static str, active: bool, color: Hsla, t: &Theme) -> impl IntoElement {
    let rest = [6., 10., 7., 9.];
    div().flex().items_center().gap(px(2.)).h(px(18.)).children((0..4).map(move |i| {
        let bar = div().w(px(3.)).rounded_full().bg(color).h(px(rest[i]));
        if !active || t.reduce_motion {
            return bar.into_any_element();
        }
        let ms = [620, 480, 700, 540][i];
        bar.with_animation((id, i), Animation::new(Duration::from_millis(ms)).repeat().with_easing(bounce(ease_in_out)), move |d, p| {
            d.h(px(4. + 14. * p))
        })
        .into_any_element()
    }))
}

pub fn card(t: &Theme) -> Div {
    div().bg(t.surface).rounded(px(20.))
}

pub fn section_heading(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(18.)).font_weight(FontWeight::BOLD).text_color(t.text).child(text.into())
}

/// Small group label inside panels and settings cards.
pub fn group_label(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(text.into())
}

pub fn large_title(text: impl Into<SharedString>, t: &Theme) -> Div {
    div().text_size(px(34.)).font_weight(FontWeight::BOLD).text_color(t.text).child(text.into())
}

/// A settings row: title + optional description on the left, a control on the right.
pub fn setting_row(title: impl Into<SharedString>, desc: Option<&str>, control: impl IntoElement, t: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap_6()
        .px_6()
        .py_4()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).text_color(t.text).child(title.into()))
                .when_some(desc, |d, desc| d.child(div().mt_1().text_size(px(13.)).text_color(t.muted).child(desc.to_string()))),
        )
        .child(control)
}

pub fn divider(t: &Theme) -> Div {
    div().h(px(1.)).mx_6().bg(t.border)
}

/// Outlined segmented buttons sharing the row equally; the selected segment fills with the
/// secondary container and a check (end segments keep the pill's rounding).
pub fn segmented(id: &'static str, items: Vec<(SharedString, bool, Handler)>, t: &Theme) -> Div {
    let n = items.len();
    let hover = alpha(t.text, 0.06);
    div().flex().flex_none().h(px(40.)).rounded_full().border_1().border_color(t.outline).overflow_hidden().children(
        items.into_iter().enumerate().map(move |(i, (label, selected, on))| {
            div()
                .id((id, i))
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap_1()
                .px_4()
                .h_full()
                .when(i == 0, |d| d.rounded_l_full())
                .when(i + 1 == n, |d| d.rounded_r_full())
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .when(i + 1 < n, |d| d.border_r_1().border_color(t.outline))
                .map(|d| {
                    if selected {
                        d.bg(t.secondary_container).text_color(t.on_secondary_container).child(icon(
                            crate::assets::icon::CHECK,
                            16.,
                            t.on_secondary_container,
                        ))
                    } else {
                        d.text_color(t.text).hover(move |s| s.bg(hover))
                    }
                })
                .on_click(move |_, w, cx| on(w, cx))
                .child(label)
        }),
    )
}

/// Horizontal slider. Hit-testing uses one invisible cell per step, so it needs no
/// measured bounds: click or drag across the track to set the value.
pub fn slider(id: &'static str, value: f32, range: Range<f32>, step: f32, width: f32, t: &Theme, on_change: Rc<dyn Fn(f32, &mut Window, &mut App)>) -> Div {
    let steps = ((range.end - range.start) / step).round() as usize;
    let frac = ((value - range.start) / (range.end - range.start)).clamp(0., 1.);
    let knob = 20.;
    div()
        .relative()
        .w(px(width))
        .h(px(32.))
        .flex_none()
        .child(div().absolute().left_0().right_0().top(px(13.)).h(px(6.)).rounded_full().bg(t.secondary_container))
        .child(div().absolute().left_0().top(px(13.)).h(px(6.)).rounded_full().bg(t.primary).w(px(width * frac)))
        .child(div().absolute().top(px(6.)).left(px((width - knob) * frac)).size(px(knob)).rounded_full().bg(t.primary).shadow_sm())
        .child(div().absolute().inset_0().flex().children((0..=steps).map(move |i| {
            let v = range.start + i as f32 * step;
            let (a, b) = (on_change.clone(), on_change.clone());
            div()
                .id((id, i))
                .flex_1()
                .h_full()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, w, cx| a(v, w, cx))
                .on_mouse_move(move |e: &MouseMoveEvent, w, cx| {
                    // Only on a new step: every callback saves prefs, and firing per pixel froze the app while dragging.
                    if e.pressed_button == Some(MouseButton::Left) && (v - value).abs() > step / 2. {
                        b(v, w, cx)
                    }
                })
        })))
}

/// Material switch: outlined track with a small thumb when off, filled with a check when on.
pub fn switch(id: impl Into<ElementId>, on: bool, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .w(px(52.))
        .h(px(32.))
        .px(px(if on { 4. } else { 7. }))
        .rounded_full()
        .cursor_pointer()
        .map(|d| if on { d.bg(t.primary).justify_end() } else { d.bg(t.surface_top).border_2().border_color(t.outline) })
        .child(
            div()
                .size(px(if on { 24. } else { 16. }))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(if on { t.on_primary } else { t.outline })
                .when(on, |d| d.child(icon(crate::assets::icon::CHECK, 14., t.primary))),
        )
}

pub fn swatch(id: impl Into<ElementId>, color: Hsla, selected: bool, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(36.))
        .rounded_full()
        .p(px(3.))
        .border_2()
        .border_color(if selected { t.text } else { gpui::transparent_black() })
        .cursor_pointer()
        .child(
            div()
                .size_full()
                .rounded_full()
                .bg(color)
                .flex()
                .items_center()
                .justify_center()
                .when(selected, |d| d.child(icon(crate::assets::icon::CHECK, 16., gpui::black()))),
        )
}

/// What a message means, which sets its color: red errors, green done, amber "check this", neutral info.
#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Info,
    Success,
    Warn,
    Error,
}

impl Tone {
    /// (background, text, icon) for a toast or banner in this tone.
    pub fn colors(self, t: &Theme) -> (Hsla, Hsla, &'static str) {
        match self {
            Tone::Info => (t.text, t.bg, ic::INFO),
            Tone::Success => (t.success_container, t.on_success_container, ic::DONE),
            Tone::Warn => (t.warning_container, t.on_warning_container, ic::WARNING),
            Tone::Error => (t.danger_container, t.on_danger_container, ic::WARNING),
        }
    }
}

/// A book's cover: the site's own image when it has one (Wattpad), else a generated two-tone one.
/// Generated: the fandom picks the hue and a drawing (covers/ folder), the letter badge says the rating, scattered figures say how loved it
/// is (dots from 100 kudos, sparkles from 1k, a big star from 10k), the band carries the author and
/// the kudos. The generated cover also shows while the image loads or if it fails.
pub fn cover(m: &fander_core::library::Meta, w: f32, progress: Option<f32>, t: &Theme) -> Div {
    let label = crate::pages::library::cover_label(m);
    let (light, deep, art) = fandom_cover(&label, &m.title);
    let h = w * 1.5;
    let s = w / 170.;
    let band = 34. * s;
    // Same seed as the colors, so a cover always looks the same.
    let mut r = seed_hash(&m.title);
    let mut rand = move || {
        r = r.wrapping_mul(1103515245).wrapping_add(12345);
        (r >> 8) as f32 / (1u32 << 24) as f32
    };
    let loved = m.likes.max(m.reads / 20);
    let (count, small, big) = match loved {
        0..100 => (0, 0., 0.),
        100..1000 => (6, 4., 9.),
        1000..10000 => (5, 10., 22.),
        _ => (7, 9., 20.),
    };
    let faint = alpha(deep, 0.16);
    let mut figures: Vec<AnyElement> = (0..count)
        .map(|_| {
            let (x, y, size) = (rand() * (w - 12.), rand() * (h - band - 12.), (small + rand() * (big - small)) * s);
            let el = if loved < 1000 { div().size(px(size)).rounded_full().bg(faint) } else { div().child(icon(ic::SPARKLE, size, faint)) };
            el.absolute().left(px(x)).top(px(y)).into_any_element()
        })
        .collect();
    if loved >= 10000 {
        figures.push(div().absolute().right(px(-14. * s)).top(px(h * 0.28)).child(icon(ic::SPARKLE, 76. * s, alpha(deep, 0.2))).into_any_element());
    }
    let letter = crate::theme::rating_hue(&m.rating).and_then(|_| m.rating.trim().chars().next());
    div()
        .relative()
        .flex_none()
        .w(px(w))
        .h(px(h))
        .rounded(px(12. * s.max(0.6)))
        .overflow_hidden()
        .bg(light)
        .shadow_md()
        .flex()
        .flex_col()
        .when(!art.is_empty(), |d| {
            d.child(div().absolute().top_0().left_0().w(px(w)).h(px(h - band)).child(svg().path(format!("covers/{art}")).size_full().text_color(alpha(deep, 0.2))))
        })
        .children(figures)
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_between()
                .p(px(14. * s))
                .child(
                    div()
                        .flex()
                        .gap(px(6. * s))
                        .child(div().flex_1().text_size(px(9.5 * s)).font_weight(FontWeight::BOLD).text_color(alpha(deep, 0.8)).line_clamp(2).child(label))
                        .when_some(letter, |d, l| {
                            d.child(
                                div()
                                    .flex_none()
                                    .px(px(5. * s))
                                    .rounded(px(5. * s))
                                    .bg(alpha(deep, 0.85))
                                    .text_size(px(9.5 * s))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(light)
                                    .child(l.to_string()),
                            )
                        }),
                )
                .child(
                    div()
                        .font_family("PT Serif")
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(18. * s))
                        .line_height(relative(1.12))
                        .text_color(deep)
                        .line_clamp(5)
                        .child(m.title.clone()),
                ),
        )
        .child(
            div()
                .h(px(band))
                .flex()
                .items_center()
                .gap(px(6. * s))
                .px(px(14. * s))
                .bg(deep)
                .text_size(px(10. * s))
                .font_weight(FontWeight::MEDIUM)
                .text_color(alpha(light, 0.95))
                .child(div().flex_1().truncate().child(m.author.clone()))
                .when(m.likes > 0 && w >= 90., |d| {
                    d.child(div().flex_none().flex().items_center().gap(px(3. * s)).child(icon(ic::HEART_FILL, 10. * s, alpha(light, 0.95))).child(fander_core::compact(m.likes)))
                }),
        )
        .when(m.cover.starts_with("https://"), |d| d.child(img(m.cover.clone()).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Cover)))
        .when_some(progress.filter(|p| *p > 0.), |d, p| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(4.))
                    .bg(alpha(gpui::black(), 0.25))
                    .child(div().h_full().bg(t.primary).w(relative(p.clamp(0., 1.)))),
            )
        })
}

/// Turns bold/italic ranges plus an optional highlighted sentence into the sorted,
/// non-overlapping runs `StyledText::with_highlights` expects.
pub fn runs(styles: &[(Range<usize>, Style)], mark: Option<Range<usize>>, mark_bg: Hsla) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut cuts: Vec<usize> = styles.iter().map(|(r, _)| r).chain(mark.iter()).flat_map(|r| [r.start, r.end]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter_map(|w| {
            let seg = w[0]..w[1];
            let inside = |r: &Range<usize>| r.start <= seg.start && seg.end <= r.end;
            let mut h = HighlightStyle::default();
            let mut any = false;
            for (_, s) in styles.iter().filter(|(r, _)| inside(r)) {
                if s.bold {
                    h.font_weight = Some(FontWeight::BOLD);
                }
                if s.italic {
                    h.font_style = Some(FontStyle::Italic);
                }
                any = true;
            }
            if mark.as_ref().is_some_and(inside) {
                h.background_color = Some(mark_bg);
                any = true;
            }
            any.then_some((seg, h))
        })
        .collect()
}

/// Shortest the scrollbar's thumb gets, so it stays easy to grab on very long pages.
const MIN_THUMB: f32 = 32.;

/// The thumb's (top, height) on a track `track` px long, for a view that shows `shown` (0..1)
/// of the content and is `pos` (0..1) of the way down.
fn thumb(track: f32, pos: f32, shown: f32) -> (f32, f32) {
    let h = (track * shown).max(MIN_THUMB).min(track);
    ((track - h) * pos.clamp(0., 1.), h)
}

/// What a scrollbar moves: a scrolling div, or a list counted in items. Unmeasured list items
/// count as 0 px in gpui, so pixels would make the bar jump as the book gets measured; items don't.
#[derive(Clone)]
enum Scrolled {
    Div(ScrollHandle),
    Items(ListState),
}

impl Scrolled {
    fn view(&self) -> Bounds<Pixels> {
        match self {
            Scrolled::Div(h) => h.bounds(),
            Scrolled::Items(l) => l.viewport_bounds(),
        }
    }

    /// For lists: the item at the top (with the part of it scrolled past) and how many items show.
    fn items(l: &ListState) -> (f32, f32) {
        let (view, top) = (l.viewport_bounds(), l.logical_scroll_top());
        let (mut start, mut shown, mut ix) = (top.item_ix as f32, 0., top.item_ix);
        while let Some(b) = l.bounds_for_item(ix).filter(|b| b.top() < view.bottom()) {
            let h = f32::from(b.size.height).max(1.);
            if ix == top.item_ix {
                start += f32::from(top.offset_in_item) / h;
            }
            shown += (f32::from(b.bottom().min(view.bottom()) - b.top().max(view.top())) / h).max(0.);
            ix += 1;
        }
        (start, shown)
    }

    /// How far down (0..1) and how much of the content shows (0..1); `None` when it all fits.
    fn metrics(&self) -> Option<(f32, f32)> {
        match self {
            Scrolled::Div(h) => {
                let (max, view) = (f32::from(h.max_offset().height), f32::from(h.bounds().size.height));
                (max > 0.5 && view > 0.).then(|| (-f32::from(h.offset().y) / max, view / (view + max)))
            }
            Scrolled::Items(l) => {
                if l.max_offset_for_scrollbar().height <= px(0.5) {
                    return None;
                }
                let (start, shown) = Self::items(l);
                let n = l.item_count() as f32;
                Some((start / (n - shown).max(1.), shown / n))
            }
        }
    }

    fn scroll_to(&self, pos: f32) {
        let pos = pos.clamp(0., 1.);
        match self {
            Scrolled::Div(h) => h.set_offset(point(h.offset().x, -h.max_offset().height * pos)),
            Scrolled::Items(l) => {
                let at = pos * (l.item_count() as f32 - Self::items(l).1).max(0.);
                let ix = at as usize;
                // At the item's top first: only items from the top down report their height.
                l.scroll_to(ListOffset { item_ix: ix, offset_in_item: px(0.) });
                if let Some(b) = l.bounds_for_item(ix) {
                    l.scroll_to(ListOffset { item_ix: ix, offset_in_item: b.size.height * at.fract() });
                }
            }
        }
    }
}

thread_local! {
    /// The scrollbar being dragged, known by its view's bounds (one pointer, one drag), and where
    /// on the thumb it was grabbed.
    static DRAG: Cell<Option<(Bounds<Pixels>, f32)>> = const { Cell::new(None) };
}

/// Vertical scrollbar for a div scrolled by `scroll`: thin and quiet, darker and wider under the
/// pointer. Add it as the last child of that div (`.track_scroll(scroll)`); it shows only when
/// the content is taller than the view, can be dragged or clicked, and keeps clear of the
/// window's resize edge.
pub fn scrollbar(scroll: &ScrollHandle, t: &Theme) -> impl IntoElement {
    bar(Scrolled::Div(scroll.clone()), 0., t)
}

/// The same bar for a `list`, starting `top` px below the top of its view.
pub fn list_scrollbar(list: &ListState, top: f32, t: &Theme) -> impl IntoElement {
    bar(Scrolled::Items(list.clone()), top, t)
}

fn bar(src: Scrolled, inset: f32, t: &Theme) -> impl IntoElement {
    let (rest, hot, track_hot) = (alpha(t.text, 0.24), alpha(t.text, 0.46), alpha(t.text, 0.06));
    canvas(
        move |_, window, _| {
            let (pos, shown) = src.metrics()?;
            let view = src.view();
            // 6 px in from the right: the window's resize edge is there.
            let strip = Bounds::from_corners(point(view.right() - px(20.), view.top() + px(inset + 4.)), point(view.right() - px(6.), view.bottom() - px(4.)));
            (strip.size.height >= px(MIN_THUMB)).then(|| (src, view, strip, pos, shown, window.insert_hitbox(strip, HitboxBehavior::Normal)))
        },
        move |_, state, window, _| {
            let Some((src, view, strip, pos, shown, hitbox)) = state else { return };
            let track = f32::from(strip.size.height);
            let (top, h) = thumb(track, pos, shown);
            let dragging = DRAG.get().is_some_and(|(v, _)| v == view);
            let lit = dragging || hitbox.is_hovered(window);
            if lit {
                window.paint_quad(fill(strip, track_hot).corner_radii(px(7.)));
            }
            let w = if lit { 8. } else { 5. };
            let thumb_bounds = Bounds::new(point(strip.center().x - px(w / 2.), strip.top() + px(top)), size(px(w), px(h)));
            window.paint_quad(fill(thumb_bounds, if lit { hot } else { rest }).corner_radii(px(w / 2.)));

            let to = move |y: f32, grab: f32| (y - grab) / (track - h).max(1.);
            let down = src.clone();
            let over = hitbox.clone();
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !over.is_hovered(window) {
                    return;
                }
                let y = f32::from(e.position.y - strip.top());
                // A click on the track brings the thumb's middle under the pointer.
                let on_thumb = (top..top + h).contains(&y);
                let grab = if on_thumb { y - top } else { h / 2. };
                if !on_thumb {
                    down.scroll_to(to(y, grab));
                }
                DRAG.set(Some((view, grab)));
                window.refresh();
                // Only the press: moves still reach the page (the reader keeps its bars up while they come).
                cx.stop_propagation();
            });
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                match DRAG.get() {
                    // The button can come up where no bar saw it (the bar went away).
                    Some((v, _)) if v == view && e.pressed_button != Some(MouseButton::Left) => DRAG.set(None),
                    Some((v, grab)) if v == view => {
                        src.scroll_to(to(f32::from(e.position.y - strip.top()), grab));
                        window.refresh();
                    }
                    _ if hitbox.is_hovered(window) != lit => window.refresh(),
                    _ => {}
                }
            });
            window.on_mouse_event(move |e: &MouseUpEvent, _, window, _| {
                if e.button == MouseButton::Left && DRAG.get().is_some_and(|(v, _)| v == view) {
                    DRAG.set(None);
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_0()
}

pub use fander_core::compact;

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn merges_styles_and_mark() {
        let italic = Style { italic: true, bold: false };
        let r = runs(&[(2..6, italic)], Some(4..10), gpui::red());
        let ranges: Vec<_> = r.iter().map(|(r, _)| r.clone()).collect();
        assert_eq!(ranges, [2..4, 4..6, 6..10]);
        assert!(r[0].1.background_color.is_none() && r[0].1.font_style.is_some());
        assert!(r[1].1.background_color.is_some() && r[1].1.font_style.is_some());
        assert!(r[2].1.background_color.is_some() && r[2].1.font_style.is_none());
        assert!(runs(&[], None, gpui::red()).is_empty());
    }

    #[::core::prelude::v1::test]
    fn compact_numbers() {
        assert_eq!(compact(999), "999");
        assert_eq!(compact(1234), "1.2k");
        assert_eq!(compact(45_600), "45k");
        assert_eq!(compact(1_234_567), "1.2M");
    }

    #[::core::prelude::v1::test]
    fn easing_bounds() {
        assert_eq!(ease_out(0.), 0.);
        assert_eq!(ease_out(1.), 1.);
        assert!(ease_out(0.5) > 0.5, "decelerates");
    }

    #[::core::prelude::v1::test]
    fn scrollbar_thumb() {
        assert_eq!(thumb(400., 0., 0.5), (0., 200.));
        assert_eq!(thumb(400., 1., 0.5), (200., 200.));
        assert_eq!(thumb(400., 2., 0.5), (200., 200.), "clamped to the track");
        assert_eq!(thumb(400., 1., 0.001), (400. - MIN_THUMB, MIN_THUMB), "long content keeps a grabbable thumb");
        assert_eq!(thumb(20., 0., 0.001), (0., 20.), "never taller than the track");
    }
}

/// Round "back to top" button for the bottom-right corner of a page scrolled by `scroll`, shown
/// once the page is about two screens down. The page must re-render on scroll for it to appear.
pub fn back_to_top(id: &'static str, scroll: &ScrollHandle, t: &Theme) -> Option<Div> {
    let height = scroll.bounds().size.height;
    let from = -scroll.offset().y;
    if height <= px(0.) || from < height * 2. {
        return None;
    }
    let (handle, reduce) = (scroll.clone(), t.reduce_motion);
    let hover = mix(t.primary_container, t.on_primary_container, 0.08);
    let button = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(48.))
        .rounded_full()
        .bg(t.primary_container)
        .shadow_md()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(ic::UP, 22., t.on_primary_container))
        .on_click(move |_, _, cx| {
            let handle = handle.clone();
            let x = handle.offset().x;
            if reduce {
                handle.set_offset(point(x, px(0.)));
                return cx.refresh_windows();
            }
            // A short eased glide instead of a jump; gpui scroll handles don't animate by themselves.
            cx.spawn(async move |cx| {
                let start = handle.offset().y;
                for step in 1..=18 {
                    cx.background_executor().timer(Duration::from_millis(16)).await;
                    handle.set_offset(point(x, start * (1. - ease_out(step as f32 / 18.))));
                    if cx.update(|cx| cx.refresh_windows()).is_err() {
                        break;
                    }
                }
            })
            .detach();
        });
    Some(div().absolute().right(px(32.)).bottom(px(32.)).child(button))
}

/// Width of every page's column, so titles and content start at the same place on every page.
pub const PAGE_MAX: f32 = 1040.;

/// A page's scrolling content: one centred column of `PAGE_MAX`, the same padding everywhere.
/// Narrower content (forms, details) sits at its left edge, under the title.
pub fn page(content: impl IntoElement) -> Div {
    div().flex().justify_center().px_10().pt_10().pb_16().child(div().w_full().max_w(px(PAGE_MAX)).child(content))
}
