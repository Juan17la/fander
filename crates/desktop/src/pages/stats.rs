//! "Your reading": this year's reading time, top stories, fandoms and tags, as cards; and
//! Rewind, the same cards one at a time in full screen, offered every January for last year.

use crate::assets::icon;
use crate::theme::{Theme, alpha, mix};
use crate::widgets::*;
use crate::{Fander, Page};
use fander_core::stats::{self, Slide};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::rc::Rc;

#[derive(Default)]
pub struct StatsState {
    pub year: i32,
    years: Vec<i32>,
    cards: Vec<Slide>,
    /// Last year, in January only: the Rewind the button plays.
    rewind: Option<i32>,
}

pub struct Rewind {
    year: i32,
    pub(crate) slides: Vec<Slide>,
    pub(crate) at: usize,
}

impl Fander {
    /// Loads the cards for `year` (None: this year) and shows the page.
    pub(crate) fn open_stats(&mut self, year: Option<i32>, cx: &mut Context<Self>) {
        let lib = self.lib.lock().unwrap();
        let this = lib.this_year().unwrap_or_default();
        let year = year.unwrap_or(this);
        let mut years = lib.reading_years().unwrap_or_default();
        if !years.contains(&this) {
            years.insert(0, this);
        }
        let cards = lib.year_stats(year).map(|s| stats::slides(&s, false)).unwrap_or_default();
        let rewind = lib.rewind_year().ok().flatten();
        drop(lib);
        self.stats = StatsState { year, years, cards, rewind };
        self.go(Page::Stats, cx);
    }

    pub(crate) fn open_rewind(&mut self, year: i32, cx: &mut Context<Self>) {
        let lib = self.lib.lock().unwrap();
        let Ok(st) = lib.year_stats(year) else { return };
        drop(lib);
        self.rewind = Some(Rewind { year, slides: stats::slides(&st, true), at: 0 });
        cx.notify();
    }

    /// Next (+1) or previous (-1) Rewind card; past the last one closes it.
    pub(crate) fn rewind_step(&mut self, step: isize, cx: &mut Context<Self>) {
        if let Some(r) = self.rewind.as_mut() {
            let at = r.at as isize + step;
            if at >= r.slides.len() as isize {
                self.rewind = None;
            } else {
                r.at = at.max(0) as usize;
            }
            cx.notify();
        }
    }

    pub(crate) fn render_stats(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let s = &self.stats;
        let weak = cx.entity().downgrade();
        let years = s
            .years
            .iter()
            .take(5)
            .map(|&y| {
                let weak = weak.clone();
                let on: Handler = Rc::new(move |_, cx| {
                    weak.update(cx, |this, cx| this.open_stats(Some(y), cx)).ok();
                });
                (y.to_string().into(), y == s.year, on)
            })
            .collect();
        let rewind = s.rewind;
        // Two columns, filled alternately, so cards of different heights pack well.
        let column = |odd: usize| {
            div().flex().flex_col().gap_4().flex_1().min_w_0().children(
                s.cards.iter().enumerate().filter(|(i, _)| i % 2 == odd).map(|(_, c)| slide_card(c, &t)),
            )
        };
        let scroll = self.scroll("stats");
        div().id("stats").size_full().overflow_y_scroll().track_scroll(&scroll).child(
            page(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .w_full()
                    .max_w(px(840.))
                    .child(
                        div().child(large_title("Your reading", &t)).child(
                            div()
                                .mt_1()
                                .text_size(px(15.))
                                .text_color(t.muted)
                                .child("Your time in the reader here and on synced devices. Each January, Rewind sums up the year."),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(segmented("stats-year", years, &t))
                            .when_some(rewind, |d, year| {
                                d.child(
                                    filled_button("stats-rewind", Some(icon::SPARKLE), format!("Play {year} Rewind"), &t)
                                        .on_click(cx.listener(move |this, _, _, cx| this.open_rewind(year, cx))),
                                )
                            }),
                    )
                    .child(div().flex().gap_4().items_start().child(column(0)).child(column(1))),
            ),
        )
        .child(scrollbar(&scroll, &t))
    }

    pub(crate) fn render_rewind(&self, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let r = self.rewind.as_ref()?;
        let t = self.theme;
        let slide = &r.slides[r.at];
        // Each card gets its own colour, like turning pages.
        let (bg, fg) = [
            (t.primary_container, t.on_primary_container),
            (t.tertiary_container, t.on_tertiary_container),
            (t.secondary_container, t.on_secondary_container),
        ][r.at % 3];
        let n = r.slides.len();
        let last = r.at + 1 == n;
        // Sizes follow the window, so the card fills a small window and a large screen alike.
        let view = window.viewport_size();
        let big = (f32::from(view.height) * 0.11).clamp(44., 96.);
        let sc = Scale { big, text: (big * 0.24).clamp(16., 22.) };
        let intro = slide.list.is_empty() && slide.bars.is_empty();
        let wide = !intro && view.width > px(1100.);
        let step = |id: &'static str, ic: &'static str, by: isize, cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .size(px(48.))
                .rounded(t.full())
                .bg(alpha(fg, 0.1))
                .hover(move |s| s.bg(alpha(fg, 0.18)))
                .child(icon(ic, 22., fg))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.rewind_step(by, cx);
                }))
        };
        let head = slide_head(slide, sc, fg, intro);
        let body = if intro {
            div().w_full().max_w(px(900.)).child(head)
        } else {
            let detail = div().p_6().rounded(t.r(28.)).bg(alpha(fg, 0.08)).child(slide_detail(slide, sc, fg));
            if wide {
                div().w_full().max_w(px(1180.)).flex().items_center().gap_16().child(div().flex_1().min_w_0().child(head)).child(div().w(relative(0.46)).flex_none().child(detail))
            } else {
                div().w_full().max_w(px(760.)).flex().flex_col().gap_8().child(head).child(detail)
            }
        };
        Some(
            div()
                .id("rewind")
                .absolute()
                .inset_0()
                .bg(linear_gradient(150., linear_color_stop(bg, 0.), linear_color_stop(mix(bg, fg, 0.16), 1.)))
                .text_color(fg)
                .occlude()
                .flex()
                .flex_col()
                .cursor_pointer()
                .on_click(cx.listener(|this, e: &ClickEvent, window, cx| {
                    // Left third goes back, the rest forward (like stories on a phone).
                    let back = e.position().x < window.viewport_size().width / 3.;
                    this.rewind_step(if back { -1 } else { 1 }, cx);
                }))
                .child(
                    div().flex().gap(px(6.)).px_8().pt_6().children((0..n).map(|i| {
                        div().flex_1().h(px(3.)).rounded(t.full()).bg(if i <= r.at { fg } else { alpha(fg, 0.22) })
                    })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_8()
                        .pt_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(icon(icon::MARK, sc.text * 1.3, fg))
                                .child(div().text_size(px(sc.text)).font_weight(FontWeight::SEMIBOLD).child(format!("Rewind {}", r.year))),
                        )
                        .child(
                            div()
                                .id("rewind-close")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(40.))
                                .rounded(t.full())
                                .hover(move |s| s.bg(alpha(fg, 0.12)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.rewind = None;
                                    cx.notify();
                                }))
                                .child(icon(icon::CLOSE, 22., fg)),
                        ),
                )
                .child(div().flex_1().min_h_0().flex().items_center().justify_center().px_16().py_6().child(arrive(body, ("rewind-slide", r.at), &t)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_6()
                        .pb_8()
                        .child(step("rewind-prev", icon::CHEVRON_LEFT, -1, cx).when(r.at == 0, |d| d.invisible()))
                        .child(div().w(px(sc.text * 5.)).text_center().text_size(px(sc.text * 0.85)).font_weight(FontWeight::SEMIBOLD).text_color(alpha(fg, 0.75)).child(format!("{} of {n}", r.at + 1)))
                        .child(step("rewind-next", if last { icon::CHECK } else { icon::CHEVRON_RIGHT }, 1, cx)),
                ),
        )
    }
}

/// Type sizes of a card: the Your reading cards and Rewind share one layout at two scales.
#[derive(Clone, Copy)]
struct Scale {
    big: f32,
    text: f32,
}

/// The headline shrinks with its length, so a long ship or tag list fits instead of being cut off.
fn headline_size(text: &str, big: f32) -> f32 {
    // Never below 20 px: a card's long tag list still reads as a headline.
    let floor = big.min(20.);
    floor.max(big * match text.chars().count() {
        0..=16 => 1.,
        17..=28 => 0.78,
        29..=48 => 0.62,
        49..=64 => 0.5,
        _ => 0.42,
    })
}

/// Kicker, headline and caption; `center` for Rewind's opening and closing cards.
fn slide_head(s: &Slide, sc: Scale, fg: Hsla, center: bool) -> Div {
    let muted = alpha(fg, 0.72);
    div()
        .flex()
        .flex_col()
        .gap_3()
        .when(center, |d| d.items_center().text_center())
        .child(div().text_size(px(sc.text)).font_weight(FontWeight::SEMIBOLD).text_color(muted).child(s.kicker.clone()))
        .child(div().font_family("PT Serif").text_size(px(headline_size(&s.big, sc.big))).line_height(relative(1.08)).font_weight(FontWeight::BOLD).line_clamp(3).child(s.big.clone()))
        .when(!s.caption.is_empty(), |d| d.child(div().text_size(px(sc.text)).line_height(relative(1.45)).text_color(muted).child(s.caption.clone())))
}

/// The ranked list and the bar chart.
fn slide_detail(s: &Slide, sc: Scale, fg: Hsla) -> Div {
    let muted = alpha(fg, 0.72);
    div()
        .flex()
        .flex_col()
        .gap_4()
        .when(!s.list.is_empty(), |d| {
            d.child(div().flex().flex_col().gap_3().children(s.list.iter().enumerate().map(|(i, (name, value))| {
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_size(px(sc.text))
                    .child(
                        div()
                            .size(px(sc.text * 1.7))
                            .flex_none()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(alpha(fg, if i == 0 { 0.2 } else { 0.08 }))
                            .text_size(px(sc.text * 0.8))
                            .font_weight(FontWeight::BOLD)
                            .child(format!("{}", i + 1)),
                    )
                    .child(div().flex_1().min_w_0().truncate().when(i == 0, |d| d.font_weight(FontWeight::SEMIBOLD)).child(name.clone()))
                    .child(div().flex_none().text_color(muted).child(value.clone()))
            })))
        })
        .when(!s.bars.is_empty(), |d| {
            let h = sc.big * 1.6;
            d.child(div().flex().items_end().gap_2().h(px(h + 26.)).children(s.bars.iter().map(|(label, v)| {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .gap_1()
                    .h_full()
                    .child(div().w_full().rounded(px(4.)).bg(if *v >= 1. { fg } else { alpha(fg, 0.45) }).h(px((h * v).max(3.))))
                    .child(div().text_size(px((sc.text * 0.75).max(11.))).text_color(muted).child(label.clone()))
            })))
        })
}

fn slide_card(s: &Slide, t: &Theme) -> Div {
    let sc = Scale { big: 30., text: 14. };
    card(t)
        .p_6()
        .text_color(t.text)
        .flex()
        .flex_col()
        .gap_5()
        .child(slide_head(s, sc, t.text, false))
        .when(!s.list.is_empty() || !s.bars.is_empty(), |d| d.child(slide_detail(s, sc, t.text)))
}
