//! Add story: paste a link → look it up (skeleton) → check the preview → download
//! (indeterminate progress) into the library.

use crate::assets::icon;
use crate::input::{Submit, TextInput};
use crate::theme::Theme;
use crate::widgets::*;
use crate::{Fander, Page};
use fander_core::library::Incoming;
use fander_core::source::{self, StoryInfo};
use gpui::prelude::FluentBuilder;
use gpui::*;

pub enum Lookup {
    Idle,
    Loading,
    Found { info: StoryInfo, existing: Option<i64> },
    Failed(String),
    Added(i64),
}

pub struct DownloadState {
    pub input: Entity<TextInput>,
    pub lookup: Lookup,
    pub busy: bool,
    /// Bumped per lookup so each result replays its arrival.
    pub round: usize,
}

impl DownloadState {
    pub fn new(cx: &mut Context<Fander>) -> Self {
        let input = cx.new(|cx| TextInput::new("Paste a story link, e.g. archiveofourown.org/works/…", cx).leading(icon::LINK));
        cx.subscribe(&input, |this, _, _: &Submit, cx| this.lookup(cx)).detach();
        Self { input, lookup: Lookup::Idle, busy: false, round: 0 }
    }
}

const SITES: [&str; 6] = ["Archive of Our Own", "FanFiction.net", "FictionPress", "SpaceBattles", "Sufficient Velocity", "Royal Road"];

impl Fander {
    fn lookup(&mut self, cx: &mut Context<Self>) {
        let url = self.download.input.read(cx).text().trim().to_string();
        if url.is_empty() || matches!(self.download.lookup, Lookup::Loading) {
            return;
        }
        self.download.round += 1;
        if let Err(e) = source::detect(&url) {
            self.download.lookup = Lookup::Failed(format!("{e:#}"));
            return cx.notify();
        }
        self.download.lookup = Lookup::Loading;
        cx.notify();
        let cookie = self.ao3_cookie();
        let lib = self.lib.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let info = source::fetch_info(&url, cookie.as_deref())?;
                    let existing = lib.lock().unwrap().find_by_url(&info.url)?;
                    anyhow::Ok((info, existing))
                })
                .await;
            this.update(cx, |this, cx| {
                this.download.round += 1;
                this.download.lookup = match res {
                    Ok((info, existing)) => Lookup::Found { info, existing },
                    Err(e) => Lookup::Failed(format!("{e:#}")),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn download_found(&mut self, cx: &mut Context<Self>) {
        let Lookup::Found { info, .. } = &self.download.lookup else { return };
        if self.download.busy {
            return;
        }
        let info = info.clone();
        self.download.busy = true;
        cx.notify();
        let (lib, cookie) = (self.lib.clone(), self.ao3_cookie());
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { Incoming::from_info(&info, cookie.as_deref()).and_then(|i| lib.lock().unwrap().add(i)) })
                .await;
            this.update(cx, |this, cx| {
                this.download.busy = false;
                this.refresh();
                match res {
                    Ok(id) => {
                        this.download.round += 1;
                        this.download.lookup = Lookup::Added(id);
                    }
                    Err(e) => this.notify_user(format!("Download failed: {e:#}"), true, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn reset_download(&mut self, cx: &mut Context<Self>) {
        self.download.lookup = Lookup::Idle;
        self.download.input.update(cx, |i, cx| i.set_text("", cx));
        cx.notify();
    }

    pub(crate) fn render_download(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let loading = matches!(self.download.lookup, Lookup::Loading);
        let input_row = div()
            .flex()
            .items_center()
            .gap_3()
            .child(div().flex_1().child(self.download.input.clone()))
            .child(
                outlined_button("dl-paste", Some(icon::PASTE), "Paste", &t).h(px(48.)).on_click(cx.listener(|this, _, _, cx| {
                    if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        this.download.input.update(cx, |i, cx| i.set_text(text.trim().to_string(), cx));
                        this.lookup(cx);
                    }
                })),
            )
            .child(
                filled_button("dl-lookup", (!loading).then_some(icon::SEARCH), if loading { "Looking up…" } else { "Look up" }, &t)
                    .h(px(48.))
                    .w(px(168.)) // fixed: the field must not jump when the label changes
                    .when(loading, |b| b.pl_4().child(spinner("dl-lookup-spin", 18., t.on_primary, &t)))
                    .on_click(cx.listener(|this, _, _, cx| this.lookup(cx))),
            );

        let round = self.download.round;
        let state = match &self.download.lookup {
            Lookup::Idle => self.recent_downloads(cx),
            Lookup::Loading => Some(preview_skeleton(&t).into_any_element()),
            Lookup::Failed(msg) => Some(
                div()
                    .flex()
                    .gap_4()
                    .p_6()
                    .rounded(px(20.))
                    .bg(t.danger_container)
                    .text_color(t.on_danger_container)
                    .child(icon(icon::WARNING, 22., t.on_danger_container))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().font_weight(FontWeight::BOLD).child("Couldn't get that story"))
                            .child(div().text_size(px(14.)).child(msg.clone())),
                    )
                    .into_any_element(),
            ),
            Lookup::Found { info, existing } => Some(self.preview(info, existing.is_some(), cx).into_any_element()),
            Lookup::Added(id) => {
                let id = *id;
                Some(
                    card(&t)
                        .p_8()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .child(icon(icon::DONE, 44., t.primary))
                        .child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).child("Added to your library"))
                        .child(
                            div()
                                .flex()
                                .gap_3()
                                .mt_2()
                                .child(filled_button("dl-read", Some(icon::BOOK), "Start reading", &t).on_click(cx.listener(move |this, _, _, cx| this.open_book(id, cx))))
                                .child(tonal_button("dl-again", Some(icon::PLUS), "Add another", &t).on_click(cx.listener(|this, _, _, cx| this.reset_download(cx))))
                                .child(text_button("dl-lib", None, "Go to library", &t).on_click(cx.listener(|this, _, _, cx| this.go(Page::Library, cx)))),
                        )
                        .into_any_element(),
                )
            }
        }
        .map(|el| arrive(div().child(el), ("dl-state", round), &t));

        div().id("download").size_full().overflow_y_scroll().child(
            div().flex().justify_center().px_10().pt_10().pb_16().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .w_full()
                    .max_w(px(840.))
                    .child(
                        div().child(large_title("Add a story", &t)).child(
                            div()
                                .mt_1()
                                .text_size(px(15.))
                                .text_color(t.muted)
                                .child("Paste a link and check the details before it goes into your library. It downloads straight to this computer."),
                        ),
                    )
                    .child(input_row)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_size(px(13.)).text_color(t.muted).mr_1().child("Works with"))
                            .children(SITES.iter().map(|s| chip(*s, &t))),
                    )
                    .children(state),
            ),
        )
    }

    fn preview(&self, info: &StoryInfo, existing: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let busy = self.download.busy;
        let label = info.fandoms.first().cloned().unwrap_or_else(|| info.site.clone());
        let stat = |ic: &'static str, text: String| {
            div().flex().items_center().gap_2().text_size(px(14.)).text_color(t.muted).child(icon(ic, 18., t.muted)).child(text)
        };
        card(&t).p_6().flex().gap_8().child(cover(&info.title, &info.author, &label, 170., None, &t)).child(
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
                        .child(badge(info.site.clone(), t.primary_container, t.on_primary_container))
                        .when(!info.status.is_empty(), |d| {
                            d.child(if info.status == "Complete" {
                                badge("Complete", t.tertiary_container, t.on_tertiary_container)
                            } else {
                                badge("In progress", t.secondary_container, t.on_secondary_container)
                            })
                        })
                        .when(!info.rating.is_empty(), |d| d.child(chip(info.rating.clone(), &t)))
                        .when(existing, |d| d.child(badge("In your library", t.secondary_container, t.on_secondary_container))),
                )
                .child(div().font_family("PT Serif").text_size(px(28.)).font_weight(FontWeight::BOLD).line_height(relative(1.15)).line_clamp(3).child(info.title.clone()))
                .child(div().text_size(px(15.)).text_color(t.muted).child(format!("by {}", info.author)))
                .child(
                    div()
                        .flex()
                        .gap_5()
                        .child(stat(icon::LINES, format!("{} words", compact(info.words as i64))))
                        .child(stat(icon::CONTENTS, format!("{} chapters", info.chapters))),
                )
                .when(!info.fandoms.is_empty(), |d| d.child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(info.fandoms.join(", "))))
                .when(!info.summary.is_empty(), |d| {
                    d.child(div().text_size(px(15.)).line_height(relative(1.55)).text_color(t.muted).line_clamp(7).child(info.summary.replace("\n\n", " ")))
                })
                .when(!info.tags.is_empty(), |d| d.child(div().flex().flex_wrap().gap_1().children(info.tags.iter().take(14).map(|tag| chip(tag.clone(), &t)))))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .mt_3()
                        .child(
                            filled_button(
                                "dl-go",
                                (!busy).then_some(icon::DOWNLOAD),
                                match (busy, existing) {
                                    (true, _) => "Downloading…",
                                    (false, true) => "Update in library",
                                    (false, false) => "Download to library",
                                },
                                &t,
                            )
                            .when(busy, |b| b.pl_4().child(spinner("dl-go-spin", 18., t.on_primary, &t)))
                            .on_click(cx.listener(|this, _, _, cx| this.download_found(cx))),
                        )
                        .when(!busy, |d| d.child(text_button("dl-clear", None, "Clear", &t).on_click(cx.listener(|this, _, _, cx| this.reset_download(cx))))),
                )
                .when(busy, |d| d.child(progress_indeterminate("dl-progress", &t))),
        )
    }
}

impl Fander {
    /// Idle state: the last stories downloaded from links, one click from reading.
    fn recent_downloads(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.theme;
        let recent: Vec<_> = self.books.iter().filter(|b| b.source_url.is_some()).take(4).cloned().collect();
        if recent.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .mt_4()
                .child(section_heading("Recently downloaded", &t))
                .child(card(&t).p_2().flex().flex_col().children(recent.into_iter().enumerate().map(|(i, b)| {
                    let id = b.id;
                    let hover = crate::theme::alpha(t.text, 0.05);
                    div()
                        .id(("recent", i))
                        .flex()
                        .items_center()
                        .gap_4()
                        .p_3()
                        .rounded(px(14.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(cx.listener(move |this, _, _, cx| this.open_book(id, cx)))
                        .child(cover(&b.meta.title, &b.meta.author, &crate::pages::library::cover_label(&b.meta), 40., Some(b.progress as f32), &t))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).truncate().child(b.meta.title.clone()))
                                .child(div().text_size(px(13.)).text_color(t.muted).truncate().child(format!(
                                    "{} · {} · {} words",
                                    b.meta.author,
                                    b.meta.site,
                                    compact(b.meta.words)
                                ))),
                        )
                        .child(icon(icon::CHEVRON_RIGHT, 18., t.muted))
                })))
                .into_any_element(),
        )
    }
}

/// Placeholder in the shape of the preview card while the story is looked up.
fn preview_skeleton(t: &Theme) -> impl IntoElement {
    let line = |i: usize, w: f32, h: f32| skeleton(("dl-sk", i), relative(w).into(), h, 6., t);
    card(t)
        .p_6()
        .flex()
        .gap_8()
        .child(skeleton("dl-sk-cover", px(170.).into(), 255., 12., t))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .flex_1()
                .child(div().flex().gap_2().child(skeleton("dl-sk-b1", px(110.).into(), 24., 12., t)).child(skeleton("dl-sk-b2", px(80.).into(), 24., 12., t)))
                .child(line(0, 0.8, 30.))
                .child(line(1, 0.35, 16.))
                .child(div().h(px(6.)))
                .child(line(2, 1., 14.))
                .child(line(3, 0.95, 14.))
                .child(line(4, 0.6, 14.)),
        )
}
