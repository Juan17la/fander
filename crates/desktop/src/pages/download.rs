//! Adding a story by link, inside Find: a pasted link is looked up (skeleton), its preview
//! checked, then downloaded in the background (Activity), so the next one can go in right away.

use crate::assets::icon;
use crate::theme::Theme;
use crate::widgets::*;
use crate::Fander;
use fander_core::source::{self, StoryInfo};
use gpui::prelude::FluentBuilder;
use gpui::*;

pub enum Lookup {
    Idle,
    Loading,
    Found { info: StoryInfo, existing: Option<i64> },
    Failed(String),
}

pub struct DownloadState {
    pub lookup: Lookup,
    /// Bumped per lookup so each result replays its arrival.
    pub round: usize,
}

impl DownloadState {
    pub fn new() -> Self {
        Self { lookup: Lookup::Idle, round: 0 }
    }
}

impl Fander {
    pub(crate) fn lookup(&mut self, url: String, cx: &mut Context<Self>) {
        if matches!(self.download.lookup, Lookup::Loading) {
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
        let info = info.clone();
        self.start_download(info.url.clone(), info.title.clone(), Some(info), cx);
        self.reset_download(cx);
    }

    /// Back to searching: the link leaves the box, earlier results show again.
    pub(crate) fn reset_download(&mut self, cx: &mut Context<Self>) {
        self.download.lookup = Lookup::Idle;
        self.find.words.update(cx, |i, cx| i.set_text("", cx));
        cx.notify();
    }

    /// The looked-up story (or its skeleton, or why it failed); None when nothing was pasted.
    pub(crate) fn lookup_view(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.theme;
        let round = self.download.round;
        let state = match &self.download.lookup {
            Lookup::Idle => return None,
            Lookup::Loading => preview_skeleton(&t).into_any_element(),
            Lookup::Failed(msg) => div()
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
                        .flex_1()
                        .child(div().font_weight(FontWeight::BOLD).child("Couldn't get that story"))
                        .child(div().text_size(px(14.)).child(msg.clone())),
                )
                .child(text_button("dl-fail-clear", None, "Clear", &t).on_click(cx.listener(|this, _, _, cx| this.reset_download(cx))))
                .into_any_element(),
            Lookup::Found { info, existing } => self.preview(info, existing.is_some(), cx).into_any_element(),
        };
        Some(arrive(div().child(state), ("dl-state", round), &t).into_any_element())
    }

    fn preview(&self, info: &StoryInfo, existing: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let busy = self.is_downloading(&info.url);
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
                .when(!info.facts().is_empty(), |d| d.child(div().text_size(px(14.)).text_color(t.muted).child(info.facts().join(" · "))))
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
                            .when(!busy, |b| b.on_click(cx.listener(|this, _, _, cx| this.download_found(cx)))),
                        )
                        .child(text_button("dl-clear", None, "Clear", &t).on_click(cx.listener(|this, _, _, cx| this.reset_download(cx)))),
                ),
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
