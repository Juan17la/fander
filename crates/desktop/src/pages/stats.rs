//! "Your reading": this year's reading time, top stories, fandoms and tags, as cards; and
//! Rewind, the same cards one at a time in full screen, offered every January for last year.

use crate::assets::icon;
use crate::theme::{Theme, alpha};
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
}

pub struct Rewind {
    year: i32,
    slides: Vec<Slide>,
    at: usize,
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
        drop(lib);
        self.stats = StatsState { year, years, cards };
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
        let year = s.year;
        let has_reading = s.cards.first().is_some_and(|c| c.kicker != "Nothing yet");
        // Two columns, filled alternately, so cards of different heights pack well.
        let column = |odd: usize| {
            div().flex().flex_col().gap_4().flex_1().min_w_0().children(
                s.cards.iter().enumerate().filter(|(i, _)| i % 2 == odd).map(|(_, c)| slide_card(c, &t)),
            )
        };
        div().id("stats").size_full().overflow_y_scroll().child(
            div().flex().justify_center().px_10().pt_10().pb_16().child(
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
                                .child("Time spent in the reader on this computer and on the devices you sync with. Every January, Rewind sums up your year."),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(segmented("stats-year", years, &t))
                            .when(has_reading, |d| {
                                d.child(
                                    filled_button("stats-rewind", Some(icon::SPARKLE), format!("Play {year} Rewind"), &t)
                                        .on_click(cx.listener(move |this, _, _, cx| this.open_rewind(year, cx))),
                                )
                            }),
                    )
                    .child(div().flex().gap_4().items_start().child(column(0)).child(column(1))),
            ),
        )
    }

    pub(crate) fn render_rewind(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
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
        Some(
            div()
                .id("rewind")
                .absolute()
                .inset_0()
                .bg(bg)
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
                    div().flex().gap_2().px_8().pt_6().children((0..n).map(|i| {
                        div().flex_1().h(px(4.)).rounded_full().bg(if i <= r.at { fg } else { alpha(fg, 0.25) })
                    })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_8()
                        .pt_4()
                        .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(format!("Fander Rewind {}", r.year)))
                        .child(
                            div()
                                .id("rewind-close")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(40.))
                                .rounded_full()
                                .hover(move |s| s.bg(alpha(fg, 0.12)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.rewind = None;
                                    cx.notify();
                                }))
                                .child(icon(icon::CLOSE, 22., fg)),
                        ),
                )
                .child(
                    div().flex_1().flex().items_center().justify_center().px_16().child(
                        arrive(
                            div().w_full().max_w(px(720.)).flex().flex_col().gap_5().child(slide_body(slide, 64., fg)),
                            ("rewind-slide", r.at),
                            &t,
                        ),
                    ),
                )
                .child(
                    div()
                        .pb_6()
                        .text_center()
                        .text_size(px(13.))
                        .text_color(alpha(fg, 0.7))
                        .child(if r.at + 1 == n { "Click to close" } else { "Click or press → for the next one" }),
                ),
        )
    }
}

/// Kicker, big line, caption, ranked list and bars, sized from `big` (Rewind is larger).
fn slide_body(s: &Slide, big: f32, fg: Hsla) -> Div {
    let muted = alpha(fg, 0.72);
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(div().text_size(px(big * 0.3)).font_weight(FontWeight::SEMIBOLD).text_color(muted).child(s.kicker.clone()))
        .child(div().font_family("PT Serif").text_size(px(big)).line_height(relative(1.1)).font_weight(FontWeight::BOLD).line_clamp(3).child(s.big.clone()))
        .when(!s.caption.is_empty(), |d| d.child(div().text_size(px(big * 0.27)).line_height(relative(1.45)).text_color(muted).child(s.caption.clone())))
        .when(!s.list.is_empty(), |d| {
            d.child(div().mt_2().flex().flex_col().gap_2().children(s.list.iter().enumerate().map(|(i, (name, value))| {
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_size(px(big * 0.24))
                    .child(div().w(px(big * 0.4)).flex_none().font_weight(FontWeight::BOLD).text_color(muted).child(format!("{}", i + 1)))
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                    .child(div().flex_none().text_color(muted).child(value.clone()))
            })))
        })
        .when(!s.bars.is_empty(), |d| {
            let h = big * 1.6;
            d.child(div().mt_2().flex().items_end().gap_2().h(px(h + 26.)).children(s.bars.iter().map(|(label, v)| {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .gap_1()
                    .h_full()
                    .child(div().w_full().rounded(px(4.)).bg(if *v >= 1. { fg } else { alpha(fg, 0.45) }).h(px((h * v).max(3.))))
                    .child(div().text_size(px(11.)).text_color(muted).child(label.clone()))
            })))
        })
}

fn slide_card(s: &Slide, t: &Theme) -> Div {
    card(t).p_6().text_color(t.text).child(slide_body(s, 30., t.text))
}
