//! Activity: downloads and updates running side by side in the background, then their
//! results (read it, retry it, dismiss it).

use crate::assets::icon;
use crate::widgets::*;
use crate::{Fander, Page};
use fander_core::library::Incoming;
use fander_core::source::StoryInfo;
use gpui::prelude::FluentBuilder;
use gpui::*;

pub enum JobState {
    Running,
    Done(i64),
    Failed(String),
}

pub struct Job {
    pub url: String,
    pub title: String,
    /// Re-download of a story already in the library.
    pub update: bool,
    pub state: JobState,
}

impl Job {
    pub fn running(&self) -> bool {
        matches!(self.state, JobState::Running)
    }
}

/// What an update brought: "2 new chapters", none, or just "Updated" when it can't tell.
fn update_message(title: &str, before: Option<i64>, after: Option<i64>) -> String {
    match (before, after) {
        (Some(b), Some(a)) if a > b => format!("\"{title}\": {} new {}.", a - b, if a - b == 1 { "chapter" } else { "chapters" }),
        (Some(b), Some(a)) if a == b => format!("\"{title}\" has no new chapters."),
        _ => format!("Updated \"{title}\"."),
    }
}

impl Fander {
    pub(crate) fn is_downloading(&self, url: &str) -> bool {
        self.jobs.iter().any(|j| j.running() && j.url == url)
    }

    /// Downloads (or re-downloads) a story in the background; several can run at once.
    /// `info` skips the lookup when the story was already looked up.
    pub(crate) fn start_download(&mut self, url: String, title: String, info: Option<StoryInfo>, cx: &mut Context<Self>) {
        if self.is_downloading(&url) {
            return;
        }
        let update = self.lib.lock().unwrap().find_by_url(&url).ok().flatten().is_some();
        self.jobs.retain(|j| j.url != url);
        self.jobs.insert(0, Job { url: url.clone(), title, update, state: JobState::Running });
        cx.notify();
        let (lib, cookie) = (self.lib.clone(), self.ao3_cookie());
        cx.spawn(async move |this, cx| {
            let fetch = url.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    let inc = match info {
                        Some(info) => Incoming::from_info(&info, cookie.as_deref()),
                        None => Incoming::from_url(&fetch, cookie.as_deref()),
                    }?;
                    let lib = lib.lock().unwrap();
                    let chapters = |id: Option<i64>| lib.list().ok()?.into_iter().find(|e| Some(e.id) == id).map(|e| e.meta.chapters);
                    let before = chapters(lib.find_by_url(&fetch)?);
                    let id = lib.add(inc)?;
                    Ok::<_, anyhow::Error>((id, before, chapters(Some(id))))
                })
                .await;
            this.update(cx, |this, cx| {
                this.refresh();
                let Some(job) = this.jobs.iter_mut().find(|j| j.running() && j.url == url) else { return };
                let msg = match &res {
                    Ok((_, before, after)) if job.update => update_message(&job.title, *before, *after),
                    Ok(_) => format!("\"{}\" is in your library.", job.title),
                    Err(e) => format!("\"{}\" failed: {e:#}", job.title),
                };
                job.state = match res {
                    Ok((id, ..)) => JobState::Done(id),
                    Err(e) => JobState::Failed(format!("{e:#}")),
                };
                let failed = matches!(job.state, JobState::Failed(_));
                this.notify_user(msg, if failed { Tone::Error } else { Tone::Success }, cx);
            })
            .ok();
        })
        .detach();
    }

    /// One row per job; shared by the Activity page and the Add story page.
    pub(crate) fn job_rows(&self, running_only: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = self.theme;
        self.jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| !running_only || j.running())
            .map(|(i, j)| {
                let url = j.url.clone();
                let title = j.title.clone();
                let (lead, status, color) = match &j.state {
                    JobState::Running => (spinner(("job-spin", i), 22., t.primary, &t), if j.update { "Updating…" } else { "Downloading…" }.to_string(), t.muted),
                    JobState::Done(_) => (
                        icon(icon::DONE, 22., t.primary).into_any_element(),
                        if j.update { "Updated" } else { "In your library" }.to_string(),
                        t.muted,
                    ),
                    JobState::Failed(e) => (icon(icon::WARNING, 22., t.on_danger_container).into_any_element(), e.clone(), t.on_danger_container),
                };
                let dismiss = {
                    let url = url.clone();
                    icon_button(("job-x", i), icon::CLOSE, &t).on_click(cx.listener(move |this, _, _, cx| {
                        this.jobs.retain(|j| j.running() || j.url != url);
                        cx.notify();
                    }))
                };
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .p_3()
                    .child(div().size(px(40.)).flex().flex_none().items_center().justify_center().child(lead))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).truncate().child(j.title.clone()))
                            .child(div().text_size(px(13.)).text_color(color).line_clamp(2).child(status))
                            .when(j.running(), |d| d.child(div().mt_1().child(progress_indeterminate(("job-bar", i), &t)))),
                    )
                    .map(|d| match j.state {
                        JobState::Running => d,
                        JobState::Done(id) => d
                            .child(text_button(("job-read", i), Some(icon::BOOK), "Read", &t).on_click(cx.listener(move |this, _, _, cx| this.open_book(id, cx))))
                            .child(dismiss),
                        JobState::Failed(_) => d
                            .child(text_button(("job-retry", i), Some(icon::REFRESH), "Retry", &t).on_click(cx.listener(move |this, _, _, cx| {
                                this.start_download(url.clone(), title.clone(), None, cx)
                            })))
                            .child(dismiss),
                    })
                    .into_any_element()
            })
            .collect()
    }

    pub(crate) fn render_activity(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let finished = self.jobs.iter().any(|j| !j.running());
        let rows = self.job_rows(false, cx);
        let list = self.list_progress("act-list-stop", cx);
        let body = if rows.is_empty() && list.is_none() {
            div()
                .pt_16()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(icon(icon::ACTIVITY, 40., t.subtle))
                .child(div().text_color(t.muted).child("Nothing downloading right now."))
                .child(filled_button("act-add", Some(icon::PLUS), "Add a story", &t).mt_2().on_click(cx.listener(|this, _, _, cx| this.go(Page::Find, cx))))
                .into_any_element()
        } else {
            div().flex().flex_col().gap_4().children(list).when(!rows.is_empty(), |d| d.child(card(&t).p_2().flex().flex_col().children(rows))).into_any_element()
        };
        let scroll = self.scroll("activity");
        div().id("activity").size_full().overflow_y_scroll().track_scroll(&scroll).child(
            page(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .w_full()
                    .max_w(px(840.))
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .justify_between()
                            .gap_6()
                            .child(div().child(large_title("Activity", &t)).child(div().mt_1().text_size(px(15.)).text_color(t.muted).child(
                                "Downloads and updates run in the background. Keep adding stories meanwhile.",
                            )))
                            .when(finished, |d| {
                                d.child(text_button("act-clear", None, "Clear finished", &t).on_click(cx.listener(|this, _, _, cx| {
                                    this.jobs.retain(|j| j.running());
                                    cx.notify();
                                })))
                            }),
                    )
                    .child(body),
            ),
        )
        .child(scrollbar(&scroll, &t))
    }
}

#[cfg(test)]
mod tests {
    #[::core::prelude::v1::test]
    fn update_messages_count_new_chapters() {
        assert_eq!(super::update_message("S", Some(10), Some(12)), "\"S\": 2 new chapters.");
        assert_eq!(super::update_message("S", Some(10), Some(11)), "\"S\": 1 new chapter.");
        assert_eq!(super::update_message("S", Some(10), Some(10)), "\"S\" has no new chapters.");
        assert_eq!(super::update_message("S", None, Some(3)), "Updated \"S\".");
    }
}
