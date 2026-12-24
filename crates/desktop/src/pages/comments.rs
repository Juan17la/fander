//! Comments at the bottom of an AO3 story's details: a page of them, more on demand, and a form
//! to comment on any chapter as the logged-in user.

use crate::assets::icon;
use crate::input::TextInput;
use crate::widgets::*;
use crate::{Fander, Page};
use fander_core::source::{self, Comment};
use gpui::prelude::FluentBuilder;
use gpui::*;

pub(crate) struct Comments {
    /// The story they belong to (its AO3 link).
    url: String,
    list: Vec<Comment>,
    /// Pages loaded so far.
    pages: u32,
    more: bool,
    loading: bool,
    error: Option<String>,
    /// 0-based chapter the new comment goes on.
    chapter: usize,
    input: Entity<TextInput>,
    sending: bool,
}

impl Fander {
    /// The section for `url` (an AO3 work with `chapters` chapters); None for other sites.
    /// Opening another story's details starts over, loading its first page.
    pub(crate) fn comments_section(&mut self, url: &str, chapters: i64, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Sample mode's invented works aren't on AO3: don't ask it for their comments.
        if !url.starts_with("https://archiveofourown.org/") || crate::pages::lists_page::sample() {
            return None;
        }
        if self.comments.as_ref().is_none_or(|c| c.url != url) {
            self.comments = Some(Comments {
                url: url.into(),
                list: vec![],
                pages: 0,
                more: false,
                loading: false,
                error: None,
                chapter: 0,
                input: cx.new(|cx| TextInput::new("Say something about this story", cx)),
                sending: false,
            });
            self.load_comments(cx);
        }
        let t = self.theme;
        let logged_in = self.ao3_cookie().is_some();
        let c = self.comments.as_ref()?;
        let chapters = chapters.max(1) as usize;
        let ch = c.chapter.min(chapters - 1);
        let step = |id: &'static str, ic: &'static str, to: usize, enabled: bool, cx: &mut Context<Self>| {
            icon_button(id, ic, &t).when(!enabled, |b| b.opacity(0.35)).when(enabled, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(c) = this.comments.as_mut() {
                        c.chapter = to;
                        cx.notify();
                    }
                }))
            })
        };
        let form = if logged_in {
            card(&t)
                .p_5()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(px(14.))
                        .child(div().text_color(t.muted).mr_2().child("Comment on"))
                        .child(step("cm-prev", icon::CHEVRON_LEFT, ch.saturating_sub(1), ch > 0, cx))
                        .child(div().font_weight(FontWeight::SEMIBOLD).min_w(px(110.)).flex().justify_center().child(format!("Chapter {} of {chapters}", ch + 1)))
                        .child(step("cm-next", icon::CHEVRON_RIGHT, ch + 1, ch + 1 < chapters, cx)),
                )
                .child(c.input.clone())
                .child(
                    div().flex().justify_end().child(
                        filled_button("cm-send", Some(icon::COMMENT), if c.sending { "Posting…" } else { "Post comment" }, &t)
                            .when(c.sending, |b| b.opacity(0.7).child(spinner("cm-send-spin", 18., t.on_primary, &t)))
                            .when(!c.sending, |b| b.on_click(cx.listener(move |this, _, _, cx| this.post_comment(ch, cx)))),
                    ),
                )
        } else {
            card(&t)
                .p_5()
                .flex()
                .items_center()
                .gap_4()
                .child(div().flex_1().text_size(px(14.)).text_color(t.muted).child("Log in to AO3 to leave a comment as yourself."))
                .child(tonal_button("cm-login", Some(icon::USER), "Log in to AO3", &t).on_click(cx.listener(|this, _, _, cx| this.go(Page::Settings, cx))))
        };
        let item = |cm: &Comment| {
            card(&t)
                .p_5()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .text_size(px(13.))
                        .child(div().font_weight(FontWeight::BOLD).text_color(t.text).child(cm.author.clone()))
                        .when(!cm.chapter.is_empty(), |d| d.child(chip(cm.chapter.clone(), &t)))
                        .child(div().text_color(t.muted).child(cm.date.clone())),
                )
                .children(cm.text.split("\n\n").map(|p| div().text_size(px(15.)).line_height(relative(1.55)).child(p.to_string())))
        };
        let footer = if c.loading {
            div().flex().justify_center().py_2().child(spinner("cm-loading", 24., t.primary, &t)).into_any_element()
        } else if let Some(e) = &c.error {
            div()
                .flex()
                .items_center()
                .gap_3()
                .text_size(px(14.))
                .text_color(t.danger)
                .child(icon(icon::WARNING, 18., t.danger))
                .child(div().flex_1().child(e.clone()))
                .child(text_button("cm-retry", Some(icon::REFRESH), "Try again", &t).on_click(cx.listener(|this, _, _, cx| this.load_comments(cx))))
                .into_any_element()
        } else if c.more {
            div().flex().justify_center().child(outlined_button("cm-more", None, "Load more comments", &t).on_click(cx.listener(|this, _, _, cx| this.load_comments(cx)))).into_any_element()
        } else if c.list.is_empty() {
            div().text_size(px(14.)).text_color(t.muted).child("No comments yet. Be the first!").into_any_element()
        } else {
            div().into_any_element()
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(section_heading("Comments", &t))
                .child(form)
                .children(c.list.iter().map(item))
                .child(footer)
                .into_any_element(),
        )
    }

    /// The next page of comments.
    pub(crate) fn load_comments(&mut self, cx: &mut Context<Self>) {
        let cookie = self.ao3_cookie();
        let Some(c) = self.comments.as_mut().filter(|c| !c.loading) else { return };
        c.loading = true;
        c.error = None;
        let (url, page) = (c.url.clone(), c.pages + 1);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let job_url = url.clone();
            let res = cx.background_executor().spawn(async move { source::ao3_comments(&job_url, page, cookie.as_deref()) }).await;
            this.update(cx, |this, cx| {
                // Another story was opened meanwhile.
                let Some(c) = this.comments.as_mut().filter(|c| c.url == url) else { return };
                c.loading = false;
                match res {
                    Ok((list, more)) => {
                        c.list.extend(list);
                        c.pages = page;
                        c.more = more;
                    }
                    Err(e) => c.error = Some(format!("Couldn't load the comments: {e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn post_comment(&mut self, chapter: usize, cx: &mut Context<Self>) {
        let Some(cookie) = self.ao3_cookie() else { return };
        let Some(c) = self.comments.as_mut() else { return };
        let text = c.input.read(cx).text();
        if text.trim().is_empty() {
            return self.notify_user("Write your comment first.", Tone::Warn, cx);
        }
        c.sending = true;
        let url = c.url.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let job_url = url.clone();
            let res = cx.background_executor().spawn(async move { source::ao3_comment(&job_url, chapter, &cookie, &text) }).await;
            this.update(cx, |this, cx| {
                let Some(c) = this.comments.as_mut().filter(|c| c.url == url) else { return };
                c.sending = false;
                match res {
                    Ok(()) => {
                        c.input.update(cx, |i, cx| i.set_text("", cx));
                        // Reload from the first page; AO3 lists the new comment where it belongs.
                        c.list.clear();
                        c.pages = 0;
                        this.load_comments(cx);
                        this.notify_user(format!("Comment posted on chapter {}.", chapter + 1), Tone::Success, cx);
                    }
                    Err(e) => this.notify_user(format!("{e:#}"), Tone::Error, cx),
                }
            })
            .ok();
        })
        .detach();
    }
}
