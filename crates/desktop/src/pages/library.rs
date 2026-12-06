//! Library: a "Continue reading" card in the primary container tone, then a grid of
//! generated covers.

use crate::assets::icon;
use crate::theme::alpha;
use crate::widgets::*;
use crate::{Fander, Page};
use fander_core::library::Entry;
use gpui::prelude::FluentBuilder;
use gpui::*;

fn matches(b: &Entry, q: &str) -> bool {
    q.is_empty()
        || [&b.meta.title, &b.meta.author, &b.meta.site].iter().any(|s| s.to_lowercase().contains(q))
        || b.meta.tags.iter().chain(&b.meta.fandoms).any(|s| s.to_lowercase().contains(q))
}

/// Label printed at the top of a cover: first fandom, else the site.
pub fn cover_label(b: &fander_core::library::Meta) -> String {
    b.fandoms.first().cloned().unwrap_or_else(|| b.site.clone())
}

fn percent_label(p: f64) -> String {
    match p {
        p if p <= 0.0 => "New".into(),
        p if p >= 0.995 => "Finished".into(),
        p => format!("{}%", (p * 100.).round() as i64),
    }
}

impl Fander {
    pub(crate) fn render_library(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let q = self.search.read(cx).text().trim().to_lowercase();
        let shown: Vec<(usize, &Entry)> = self.books.iter().enumerate().filter(|(_, b)| matches(b, &q)).collect();
        let total_words: i64 = self.books.iter().map(|b| b.meta.words).sum();
        let hero = self.books.iter().find(|b| b.progress > 0.0 && b.progress < 0.995).filter(|_| q.is_empty()).cloned();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_6()
            .child(
                div().child(large_title("Library", &t)).child(div().mt_1().text_size(px(14.)).text_color(t.muted).child(format!(
                    "{} {} · {} words",
                    self.books.len(),
                    if self.books.len() == 1 { "story" } else { "stories" },
                    compact(total_words)
                ))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(300.)).child(self.search.clone()))
                    .child(tonal_button("lib-import", Some(icon::IMPORT), "Import", &t).on_click(cx.listener(|this, _, _, cx| this.import_files(cx))))
                    .child(fab("lib-add", icon::PLUS, "Add story", &t).on_click(cx.listener(|this, _, _, cx| this.go(Page::Download, cx)))),
            );

        let body = if self.books.is_empty() {
            self.empty_library(cx).into_any_element()
        } else if shown.is_empty() {
            div()
                .pt_16()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(icon(icon::SEARCH, 28., t.subtle))
                .child(div().text_color(t.muted).child(format!("No stories match \"{q}\".")))
                .into_any_element()
        } else {
            let mut cards = Vec::with_capacity(shown.len());
            for (ix, b) in shown {
                cards.push(self.book_card(ix, b, cx));
            }
            div().flex().flex_wrap().gap_x(px(28.)).gap_y(px(36.)).children(cards).into_any_element()
        };

        div().id("library").size_full().overflow_y_scroll().child(
            div()
                .flex()
                .flex_col()
                .gap_8()
                .px_10()
                .pt_10()
                .pb_16()
                .child(header)
                .when_some(hero, |d, b| d.child(div().flex().flex_col().gap_4().child(section_heading("Continue reading", &t)).child(self.hero(&b, cx))))
                .when(!self.books.is_empty() && q.is_empty(), |d| d.child(section_heading("All stories", &t)))
                .child(body),
        )
    }

    fn hero(&self, b: &Entry, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let id = b.id;
        let on = t.on_primary_container;
        div()
            .flex()
            .items_center()
            .gap_8()
            .p_6()
            .rounded(px(28.))
            .bg(t.primary_container)
            .text_color(on)
            .child(cover(&b.meta.title, &b.meta.author, &cover_label(&b.meta), 118., Some(b.progress as f32), &t))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_family("PT Serif").text_size(px(28.)).font_weight(FontWeight::BOLD).line_height(relative(1.15)).line_clamp(2).child(b.meta.title.clone()))
                    .child(div().text_size(px(15.)).text_color(alpha(on, 0.75)).child(b.meta.author.clone()))
                    .child(
                        div()
                            .mt_3()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(div().w(px(260.)).child(progress_bar(b.progress as f32, t.primary, alpha(on, 0.14), 6.)))
                            .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(format!(
                                "Chapter {} of {} · {}",
                                b.chapter + 1,
                                b.meta.chapters.max(1),
                                percent_label(b.progress)
                            ))),
                    )
                    .child(
                        div().mt_4().flex().child(
                            filled_button("hero-resume", Some(icon::PLAY), "Resume", &t).on_click(cx.listener(move |this, _, _, cx| this.open_book(id, cx))),
                        ),
                    ),
            )
    }

    fn book_card(&self, ix: usize, b: &Entry, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme;
        let (id, title, url) = (b.id, b.meta.title.clone(), b.source_url.clone());
        let updating = url.as_ref().is_some_and(|u| self.updating.contains(u));
        let w = 168.;
        let action = |id: (&'static str, usize), ic: &'static str, tip: &'static str| {
            div()
                .id(id)
                .size(px(32.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(alpha(t.bg, 0.86))
                .hover(move |s| s.bg(t.surface_top))
                .cursor_pointer()
                .tooltip(move |_, cx| cx.new(|_| Tip(tip)).into())
                .child(icon(ic, 16., t.text))
        };
        let status = match b.meta.status.as_str() {
            "Complete" => Some(badge("Complete", t.tertiary_container, t.on_tertiary_container)),
            "In progress" => Some(badge("WIP", t.secondary_container, t.on_secondary_container)),
            _ => None,
        };
        div()
            .id(("book", ix))
            .group("card")
            .w(px(w))
            .flex()
            .flex_col()
            .gap(px(6.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.open_book(id, cx)))
            .child(
                div()
                    .relative()
                    .mb_1()
                    .rounded(px(12.))
                    .group_hover("card", |s| s.shadow_lg())
                    .child(cover(&b.meta.title, &b.meta.author, &cover_label(&b.meta), w, Some(b.progress as f32), &t))
                    .when(updating, |d| {
                        d.child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(12.))
                                .bg(alpha(t.bg, 0.72))
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(spinner(("upd-spin", ix), 28., t.primary, &t))
                                .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("Updating…")),
                        )
                    })
                    .when(!updating, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top_2()
                                .right_2()
                                .flex()
                                .gap_1()
                                .opacity(0.)
                                .group_hover("card", |s| s.opacity(1.))
                                .when_some(url, |d, url| {
                                    d.child(action(("upd", ix), icon::REFRESH, "Check for new chapters").on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.update_book(url.clone(), cx);
                                    })))
                                })
                                .child(action(("del", ix), icon::TRASH, "Delete").on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.delete_book(id, title.clone(), window, cx);
                                }))),
                        )
                    }),
            )
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).line_height(relative(1.25)).line_clamp(2).child(b.meta.title.clone()))
            .child(div().text_size(px(13.)).text_color(t.muted).truncate().child(if b.meta.author.is_empty() {
                "Unknown author".to_string()
            } else {
                b.meta.author.clone()
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.))
                    .text_color(t.muted)
                    .child(format!("{} ch · {}", b.meta.chapters, compact(b.meta.words)))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if b.progress > 0.0 { t.primary } else { t.muted })
                            .child(percent_label(b.progress)),
                    ),
            )
            .child(div().flex().gap_1().mt_1().overflow_hidden().children(status).children(b.meta.tags.iter().take(2).map(|tag| chip(truncate(tag, 16), &t))))
    }

    fn empty_library(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        div().pt_16().flex().justify_center().child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .max_w(px(440.))
                .child(icon(icon::MARK, 72., t.primary))
                .child(div().mt_2().text_size(px(24.)).font_weight(FontWeight::BOLD).child("Your shelf is empty"))
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(t.muted)
                        .text_center()
                        .child("Paste a link from AO3 or FanFiction.net, or import EPUB, HTML and TXT files you already have."),
                )
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .mt_3()
                        .child(filled_button("empty-add", Some(icon::PLUS), "Add a story", &t).on_click(cx.listener(|this, _, _, cx| this.go(Page::Download, cx))))
                        .child(outlined_button("empty-import", Some(icon::IMPORT), "Import files", &t).on_click(cx.listener(|this, _, _, cx| this.import_files(cx)))),
                ),
        )
    }
}

/// Plain tooltip view.
pub struct Tip(pub &'static str);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *cx.global::<crate::theme::Theme>();
        div().px_2().py_1().rounded(px(6.)).bg(t.text).text_color(t.bg).text_size(px(12.)).font_family(crate::theme::UI_FONT).child(self.0)
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}
