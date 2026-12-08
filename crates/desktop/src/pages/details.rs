//! About a story: cover, stats, the full summary and every tag, plus read / update / delete.

use crate::assets::icon;
use crate::pages::library::cover_label;
use crate::widgets::*;
use crate::{Fander, Page};
use gpui::prelude::FluentBuilder;
use gpui::*;

impl Fander {
    pub(crate) fn render_details(&mut self, id: i64, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let Some(b) = self.books.iter().find(|b| b.id == id).cloned() else {
            // Deleted from elsewhere: nothing to show.
            return div().p_10().child(text_button("info-back", Some(icon::BACK), "Library", &t).on_click(cx.listener(|this, _, _, cx| this.go(Page::Library, cx)))).into_any_element();
        };
        let m = &b.meta;
        let updating = b.source_url.as_ref().is_some_and(|u| self.is_downloading(u));
        let stat = |ic: &'static str, text: String| div().flex().items_center().gap_2().text_size(px(14.)).text_color(t.muted).child(icon(ic, 18., t.muted)).child(text);
        let section = |title: &'static str, body: Div| div().flex().flex_col().gap_3().child(section_heading(title, &t)).child(body);
        let started = b.progress > 0.0;

        let top = card(&t).p_6().flex().gap_8().child(cover(&m.title, &m.author, &cover_label(m), 200., Some(b.progress as f32), &t)).child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .when(!m.site.is_empty(), |d| d.child(badge(m.site.clone(), t.primary_container, t.on_primary_container)))
                        .when(!m.status.is_empty(), |d| {
                            d.child(if m.status == "Complete" {
                                badge("Complete", t.tertiary_container, t.on_tertiary_container)
                            } else {
                                badge(m.status.clone(), t.secondary_container, t.on_secondary_container)
                            })
                        })
                        .when(!m.rating.is_empty(), |d| d.child(chip(m.rating.clone(), &t))),
                )
                .child(div().font_family("PT Serif").text_size(px(30.)).font_weight(FontWeight::BOLD).line_height(relative(1.15)).child(m.title.clone()))
                .child(div().text_size(px(15.)).text_color(t.muted).child(if m.author.is_empty() { "Unknown author".to_string() } else { format!("by {}", m.author) }))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_5()
                        .child(stat(icon::LINES, format!("{} words", compact(m.words))))
                        .child(stat(icon::CONTENTS, format!("{} chapters", m.chapters)))
                        .when(started, |d| d.child(stat(icon::BOOK, format!("Chapter {} · {}% read", b.chapter + 1, (b.progress * 100.).round() as i64)))),
                )
                .when(!m.fandoms.is_empty(), |d| d.child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(m.fandoms.join(", "))))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .mt_3()
                        .child(filled_button("info-read", Some(icon::PLAY), if started { "Resume" } else { "Start reading" }, &t).on_click(cx.listener(move |this, _, _, cx| this.open_book(id, cx))))
                        .when_some(b.source_url.clone(), |d, url| {
                            let title = m.title.clone();
                            d.child(
                                tonal_button("info-update", (!updating).then_some(icon::REFRESH), if updating { "Updating…" } else { "Check for new chapters" }, &t)
                                    .when(updating, |b| b.pl_4().child(spinner("info-upd-spin", 18., t.on_secondary_container, &t)))
                                    .when(!updating, |b| b.on_click(cx.listener(move |this, _, _, cx| this.update_book(url.clone(), title.clone(), cx)))),
                            )
                        })
                        .child(text_button("info-delete", Some(icon::TRASH), "Delete", &t).on_click(cx.listener(move |this, _, _, cx| this.delete_books(vec![id], cx)))),
                ),
        );

        let summary = (!m.summary.trim().is_empty()).then(|| {
            section(
                "Summary",
                card(&t).p_6().flex().flex_col().gap_3().children(
                    m.summary.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).map(|p| div().text_size(px(15.)).line_height(relative(1.6)).child(p.replace('\n', " "))),
                ),
            )
        });
        let tags = (!m.tags.is_empty()).then(|| section("Tags", div().flex().flex_wrap().gap_2().children(m.tags.iter().map(|tag| chip(tag.clone(), &t)))));
        let source = b.source_url.clone().map(|u| div().text_size(px(13.)).text_color(t.muted).child(format!("Source: {u}")));

        div().id("details").size_full().overflow_y_scroll().child(
            div().flex().justify_center().px_10().pt_8().pb_16().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .w_full()
                    .max_w(px(900.))
                    .child(div().flex().ml(px(-12.)).child(text_button("info-back", Some(icon::BACK), "Library", &t).on_click(cx.listener(|this, _, _, cx| this.go(Page::Library, cx)))))
                    .child(top)
                    .children(summary)
                    .children(tags)
                    .children(source),
            ),
        )
        .into_any_element()
    }
}
