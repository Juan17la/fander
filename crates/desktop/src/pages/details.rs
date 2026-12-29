//! About a story, full page: cover, stats, the full summary, relationships and every tag.
//! Library stories add read / update / delete; search results add "Add to library". AO3 stories
//! add Mark for later and Subscribe.

use crate::assets::icon;
use crate::pages::library::{badges, split_tags};
use crate::theme::Theme;
use crate::widgets::*;
use crate::{Fander, Page};
use fander_core::library::Meta;
use gpui::prelude::FluentBuilder;
use gpui::*;

/// The page itself. `reading` is (chapter, progress) for a library story; `back` and `actions`
/// come from the caller.
/// `author` replaces the plain "by …" line (search results link it to the author's page).
pub fn details_view(m: &Meta, reading: Option<(i64, f64)>, source: Option<AnyElement>, back: impl IntoElement, actions: impl IntoElement, author: Option<AnyElement>, scroll: &ScrollHandle, t: &Theme) -> Stateful<Div> {
    let t = *t;
    let stat = |ic: &'static str, text: String| div().flex().items_center().gap_2().text_size(px(14.)).text_color(t.muted).child(icon(ic, 18., t.muted)).child(text);
    let section = |title: &'static str, body: Div| div().flex().flex_col().gap_3().child(section_heading(title, &t)).child(body);
    let chips = |items: Vec<&String>| div().flex().flex_wrap().gap_2().children(items.into_iter().map(|s| chip(s.clone(), &t)));
    let (rels, tags) = split_tags(&m.tags);

    let top = card(&t).p_6().flex().gap_8().child(cover(m, 200., reading.map(|r| r.1 as f32), &t)).child(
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
                    .children(badges(m, &t)),
            )
            .child(div().font_family(t.title_font()).text_size(px(30.)).font_weight(FontWeight::BOLD).line_height(relative(1.15)).child(m.title.clone()))
            .child(author.unwrap_or_else(|| div().text_size(px(15.)).text_color(t.muted).child(if m.author.is_empty() { "Unknown author".to_string() } else { format!("by {}", m.author) }).into_any_element()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_5()
                    .child(stat(icon::LINES, format!("{} words", compact(m.words))))
                    .child(stat(icon::CONTENTS, format!("{} {}", m.chapters, if m.chapters == 1 { "chapter" } else { "chapters" })))
                    .when_some(reading.filter(|r| r.1 > 0.0), |d, (ch, p)| d.child(stat(icon::BOOK, format!("Chapter {} · {}% read", ch + 1, (p * 100.).round() as i64)))),
            )
            .when(!m.fandoms.is_empty(), |d| d.child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(m.fandoms.join(", "))))
            .child(div().flex().flex_wrap().items_center().gap_3().mt_3().child(actions)),
    );

    let summary = (!m.summary.trim().is_empty()).then(|| {
        section(
            "Summary",
            card(&t).p_6().flex().flex_col().gap_3().children(
                m.summary.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).map(|p| div().w_full().min_w_0().text_size(px(15.)).line_height(relative(1.6)).child(p.replace('\n', " "))),
            ),
        )
    });
    let rels = (!rels.is_empty()).then(|| section("Relationships", chips(rels)));
    let tags = (!tags.is_empty()).then(|| section("Tags", chips(tags)));

    div().id("details").size_full().overflow_y_scroll().track_scroll(scroll).child(
        page(
            div()
                .flex()
                .flex_col()
                .gap_6()
                .w_full()
                .max_w(px(900.))
                .child(div().flex().ml(px(-12.)).child(back))
                .child(top)
                .children(summary)
                .children(rels)
                .children(tags)
                .children(source),
        ),
    )
    .child(scrollbar(scroll, &t))
}

impl Fander {
    /// "Source: <link>" that opens the story in the browser, with a button that copies the link.
    pub(crate) fn source_link(&self, url: String, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let (open, copy) = (url.clone(), url.clone());
        div()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(13.))
            .text_color(t.muted)
            .child("Source:")
            .child(div().id("source-open").min_w_0().text_color(t.primary).cursor_pointer().hover(|s| s.underline()).child(url).on_click(move |_, _, cx| cx.open_url(&open)))
            .child(icon_button("source-copy", icon::PASTE, &t).on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                this.notify_user("Link copied", Tone::Info, cx);
            })))
            .into_any_element()
    }

    pub(crate) fn render_details(&mut self, id: i64, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        // Back to where it was opened: the Library, or a group on Lists.
        let from = self.lists.details_from;
        let back = text_button("info-back", Some(icon::BACK), if from == Page::Lists { "Back" } else { "Library" }, &t).on_click(cx.listener(move |this, _, _, cx| this.go(from, cx)));
        let Some(b) = self.books.iter().find(|b| b.id == id).cloned() else {
            // Deleted from elsewhere: nothing to show.
            return div().p_10().child(back).into_any_element();
        };
        let m = &b.meta;
        let updating = b.source_url.as_ref().is_some_and(|u| self.is_downloading(u));
        let started = b.progress > 0.0;
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(filled_button("info-read", Some(icon::PLAY), if started { "Resume" } else { "Start reading" }, &t).on_click(cx.listener(move |this, _, _, cx| this.open_book(id, cx))))
            .when_some(b.source_url.clone(), |d, url| {
                let title = m.title.clone();
                d.child(
                    tonal_button("info-update", (!updating).then_some(icon::REFRESH), if updating { "Updating…" } else { "Check for new chapters" }, &t)
                        .when(updating, |b| b.pl_4().child(spinner("info-upd-spin", 18., t.on_secondary_container, &t)))
                        .when(!updating, |b| b.on_click(cx.listener(move |this, _, _, cx| this.update_book(url.clone(), title.clone(), cx)))),
                )
            })
            .children(b.source_url.as_deref().map(|u| self.story_ao3_buttons(u, (None, None), cx)).unwrap_or_default())
            .child(
                outlined_button("info-groups", Some(icon::FOLDER), if self.groups.iter().any(|g| g.books.contains(&id)) { "Groups" } else { "Add to group" }, &t)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_group_dialog(crate::pages::groups::GroupDialog::Pick(vec![id]), cx))),
            )
            .children(self.groups.iter().filter(|g| g.books.contains(&id)).map(|g| chip(g.name.clone(), &t).text_color(t.text)))
            .child(text_button("info-delete", Some(icon::TRASH), "Delete", &t).on_click(cx.listener(move |this, _, _, cx| this.delete_books(vec![id], cx))));
        let author = self.author_links(&m.site, &m.author, 15., "info-author", cx);
        let source = b.source_url.clone().map(|u| {
            let comments = self.comments_section(&u, m.chapters, cx);
            div().flex().flex_col().gap_6().child(self.source_link(u, cx)).children(comments).into_any_element()
        });
        details_view(m, Some((b.chapter, b.progress)), source, back, actions, author, &self.scroll("details"), &t).into_any_element()
    }
}
