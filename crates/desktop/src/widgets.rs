//! Reusable Material-style building blocks with their motion: buttons, FAB, nav items,
//! chips, segmented buttons, slider, switch, progress, skeletons, spinner, waveform, covers.

use crate::theme::{Theme, alpha, cover_colors, mix};
use fander_core::book::Style;
use gpui::prelude::FluentBuilder;
use gpui::*;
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

/// Extended floating action button (rounded square, primary container).
pub fn fab(id: impl Into<ElementId>, ic: &'static str, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    let hover = mix(t.primary_container, t.on_primary_container, 0.08);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .h(px(52.))
        .pl_4()
        .pr_5()
        .rounded(px(16.))
        .bg(t.primary_container)
        .text_color(t.on_primary_container)
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .shadow_md()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(ic, 22., t.on_primary_container))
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

/// Generated two-tone pastel cover: a pastel field with the serif title and fandom label,
/// a deep band with the author, a soft spine, and a reading-progress strip.
pub fn cover(title: &str, author: &str, label: &str, w: f32, progress: Option<f32>, t: &Theme) -> Div {
    let (light, deep) = cover_colors(title);
    let h = w * 1.5;
    let s = w / 170.;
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
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_between()
                .p(px(14. * s))
                .child(div().text_size(px(9.5 * s)).font_weight(FontWeight::BOLD).text_color(alpha(deep, 0.8)).line_clamp(2).child(label.to_string()))
                .child(
                    div()
                        .font_family("PT Serif")
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(18. * s))
                        .line_height(relative(1.12))
                        .text_color(deep)
                        .line_clamp(5)
                        .child(title.to_string()),
                ),
        )
        .child(
            div()
                .h(px(34. * s))
                .flex()
                .items_center()
                .px(px(14. * s))
                .bg(deep)
                .text_size(px(10. * s))
                .font_weight(FontWeight::MEDIUM)
                .text_color(alpha(light, 0.95))
                .child(div().truncate().child(author.to_string())),
        )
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

/// "12.3k", "1.2M".
pub fn compact(n: i64) -> String {
    match n {
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 10_000 => format!("{}k", n / 1000),
        n if n >= 1_000 => format!("{:.1}k", n as f64 / 1e3),
        n => n.to_string(),
    }
}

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
}
