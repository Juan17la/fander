//! Lists: an AO3 collection, series or user's bookmarks, the user's own AO3 lists, or a Wattpad
//! reading list. Opened from a pasted link, the Lists search, an author page or the Lists page;
//! shown on Find or on Lists like the author page.
//! "Download all as a group" fetches the list page by page and downloads one story at a time,
//! with a pause between them, into a library group named after the list. Stories already in the
//! library are only added to the group, never downloaded again.

use crate::assets::icon;
use crate::pages::activity::{Job, JobState};
use crate::pages::library::short_site;
use crate::pages::lists_page::{fetch_list, list_count, personal, sample};
use crate::widgets::*;
use crate::Fander;
use fander_core::library::Incoming;
use fander_core::source::{self, ListRef, ListSummary, SearchSite, StoryInfo};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::time::Duration;

/// A list's page, inside Find.
pub struct ListView {
    /// Unique per opened page, so answers find it in either stack and an older one's are dropped.
    pub id: u64,
    pub list: ListRef,
    pub name: String,
    pub owner: String,
    pub works: Vec<StoryInfo>,
    pub total: u64,
    pub page: u32,
    pub has_more: bool,
    pub loading: bool,
    pub error: Option<String>,
}

/// A whole list being downloaded into its group (one at a time).
pub struct ListJob {
    pub url: String,
    pub name: String,
    pub total: u64,
    pub done: u64,
    pub failed: u64,
    pub stopping: bool,
    pub finished: bool,
}

/// More than this many stories: say first how long it takes and why.
const WARN_OVER: u64 = 15;

/// Between two downloads (and two list pages): AO3 rate-limits apps that ask quickly.
fn pause(list: &ListRef) -> Duration {
    Duration::from_secs(if list.site() == SearchSite::Wattpad { 1 } else { 3 })
}

impl Fander {
    /// Shows a list's works (from any page).
    pub(crate) fn open_list(&mut self, list: ListRef, name: String, owner: String, cx: &mut Context<Self>) {
        if let ListRef::Author(author) = list {
            return self.open_author(SearchSite::Ao3, author, cx);
        }
        self.go(self.stack_page(), cx);
        self.find.open = None;
        let id = self.view_id();
        self.find.list = Some(ListView { id, list, name, owner, works: vec![], total: 0, page: 0, has_more: false, loading: false, error: None });
        self.find.scroll.set_offset(point(px(0.), px(0.)));
        self.load_list(cx);
    }

    /// The list page's next page of works.
    pub(crate) fn load_list(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.find.list.as_mut() else { return };
        if v.loading {
            return;
        }
        v.loading = true;
        v.error = None;
        let (id, list, page) = (v.id, v.list.clone(), v.page + 1);
        let (cookie, user) = (self.ao3_cookie(), self.ao3_user());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { fetch_list(&list, page, cookie.as_deref(), user.as_deref()) }).await;
            this.update(cx, |this, cx| {
                // Gone back, or on to another list: drop the answer.
                let Some(v) = this.list_view(id) else { return };
                v.loading = false;
                match res {
                    Ok(found) => {
                        v.page = page;
                        v.total = found.page.total;
                        v.has_more = found.page.has_more;
                        v.works.extend(found.page.works);
                        if !found.name.is_empty() {
                            v.name = found.name;
                        }
                        if !found.owner.is_empty() {
                            v.owner = found.owner;
                        }
                    }
                    Err(e) => v.error = Some(format!("{e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// "Download all as a group": over WARN_OVER stories, asks first with a time estimate.
    fn ask_download_list(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.find.list.as_ref() else { return };
        let (list, name) = (v.list.clone(), if v.name.is_empty() { v.list.kind().to_string() } else { v.name.clone() });
        let n = v.total.max(v.works.len() as u64);
        // AO3 doesn't count some lists: then only a fully loaded one is known.
        let known = v.total > 0 || !v.has_more;
        if known && n <= WARN_OVER {
            return self.download_list(list, name, n, cx);
        }
        let wattpad = list.site() == SearchSite::Wattpad;
        let each = if wattpad { 3 } else { 6 };
        let minutes = (n * each).div_ceil(60);
        let site = if wattpad { "Wattpad" } else { "AO3" };
        let pace = format!("Fander downloads them one at a time with a short pause in between, so {site} doesn't block you for asking too much at once.");
        let keep = "Keep Fander open meanwhile; you can stop it any time, and what is downloaded stays.";
        let (title, text) = match known {
            true => (format!("Download all {n} stories?"), format!("{pace} That takes about {}. {keep}", if minutes < 2 { "a minute".to_string() } else { format!("{minutes} minutes") })),
            false => ("Download the whole list?".to_string(), format!("{site} doesn't say how many stories this list has. {pace} Each one takes about {each} seconds. {keep}")),
        };
        self.ask_plain(
            title,
            text,
            "Download all",
            move |this, cx| this.download_list(list, name, if known { n } else { 0 }, cx),
            cx,
        );
    }

    fn download_list(&mut self, list: ListRef, name: String, total: u64, cx: &mut Context<Self>) {
        if self.list_job.as_ref().is_some_and(|j| !j.finished) {
            return;
        }
        let url = list.url();
        let made = self.lib.lock().unwrap().create_group(&name, Some(&url));
        let group = match made {
            Ok(g) => g,
            Err(e) => return self.notify_user(format!("Couldn't make the group: {e:#}"), Tone::Error, cx),
        };
        self.refresh();
        self.list_job = Some(ListJob { url, name: name.clone(), total, done: 0, failed: 0, stopping: false, finished: false });
        cx.notify();
        let (lib, cookie, user, wait) = (self.lib.clone(), self.ao3_cookie(), self.ao3_user(), pause(&list));
        cx.spawn(async move |this, cx| {
            let stopping = |cx: &mut AsyncApp| this.read_with(cx, |this, _| this.list_job.as_ref().is_none_or(|j| j.stopping)).unwrap_or(true);
            let mut error = None;
            'pages: for page in 1.. {
                if stopping(cx) {
                    break;
                }
                let (asked, c, u) = (list.clone(), cookie.clone(), user.clone());
                let found = match cx.background_executor().spawn(async move { source::list_works(&asked, page, c.as_deref(), u.as_deref()) }).await {
                    Ok(f) => f,
                    Err(e) => {
                        error = Some(format!("{e:#}"));
                        break;
                    }
                };
                this.update(cx, |this, _| {
                    if let Some(j) = this.list_job.as_mut() {
                        j.total = j.total.max(found.page.total);
                    }
                })
                .ok();
                for w in found.page.works {
                    if stopping(cx) {
                        break 'pages;
                    }
                    let existing = lib.lock().unwrap().find_by_url(&w.url).ok().flatten();
                    let id = match existing {
                        Some(id) => Some(id),
                        None => {
                            // Each download shows in Activity like any other.
                            this.update(cx, |this, cx| {
                                this.jobs.retain(|j| j.url != w.url);
                                this.jobs.insert(0, Job { url: w.url.clone(), title: w.title.clone(), update: false, state: JobState::Running });
                                cx.notify();
                            })
                            .ok();
                            let (info, l, c) = (w.clone(), lib.clone(), cookie.clone());
                            let res = cx
                                .background_executor()
                                .spawn(async move {
                                    // Subscribed works come with only a title and author: look them up for the rest.
                                    let inc = if info.chapters.is_empty() { Incoming::from_url(&info.url, c.as_deref()) } else { Incoming::from_info(&info, c.as_deref()) };
                                    inc.and_then(|inc| l.lock().unwrap().add(inc))
                                })
                                .await;
                            this.update(cx, |this, cx| {
                                this.refresh();
                                if let Some(job) = this.jobs.iter_mut().find(|j| j.running() && j.url == w.url) {
                                    job.state = match &res {
                                        Ok(id) => JobState::Done(*id),
                                        Err(e) => JobState::Failed(format!("{e:#}")),
                                    };
                                }
                                cx.notify();
                            })
                            .ok();
                            cx.background_executor().timer(wait).await;
                            res.ok()
                        }
                    };
                    if let Some(id) = id {
                        let _ = lib.lock().unwrap().add_to_group(group, id);
                    }
                    this.update(cx, |this, cx| {
                        if let Some(j) = this.list_job.as_mut() {
                            j.done += 1;
                            j.failed += id.is_none() as u64;
                        }
                        this.refresh();
                        cx.notify();
                    })
                    .ok();
                }
                if !found.page.has_more {
                    break;
                }
                cx.background_executor().timer(wait).await;
            }
            this.update(cx, |this, cx| {
                let Some(j) = this.list_job.as_mut() else { return };
                j.finished = true;
                let got = j.done - j.failed;
                let msg = match &error {
                    Some(e) => format!("\"{}\" stopped: {e}", j.name),
                    None => format!(
                        "\"{}\": {got} {} in its group{}.",
                        j.name,
                        if got == 1 { "story" } else { "stories" },
                        if j.failed > 0 { format!(", {} failed (see Activity)", j.failed) } else { String::new() }
                    ),
                };
                this.refresh();
                this.notify_user(msg, if error.is_some() { Tone::Error } else { Tone::Success }, cx);
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn stop_list(&mut self, cx: &mut Context<Self>) {
        if let Some(j) = self.list_job.as_mut() {
            j.stopping = true;
        }
        cx.notify();
    }

    /// The list download's progress, with Stop: on the list page and in Activity.
    pub(crate) fn list_progress(&self, id: &'static str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.theme;
        let j = self.list_job.as_ref().filter(|j| !j.finished)?;
        let failed = if j.failed > 0 { format!(" · {} failed", j.failed) } else { String::new() };
        let text = match (j.stopping, j.total) {
            (true, _) => format!("Stopping \"{}\" after this story…", j.name),
            // Not counted by AO3 (total 0): what is done so far, and a bar that only says it is working.
            (false, 0) => format!("\"{}\": {} so far{failed}", j.name, j.done),
            (false, total) => format!("\"{}\": {} of {total}{failed}", j.name, j.done),
        };
        let bar = if j.total == 0 { progress_indeterminate((id, 1usize), &t) } else { progress_bar(j.done as f32 / j.total as f32, t.primary, t.surface, 6.).into_any_element() };
        Some(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .p_5()
                .rounded(t.r(20.))
                .bg(t.secondary_container)
                .text_color(t.on_secondary_container)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(icon(icon::FOLDER, 22., t.on_secondary_container))
                        .child(div().flex_1().min_w_0().font_weight(FontWeight::SEMIBOLD).truncate().child(text))
                        .when(!j.stopping, |d| d.child(outlined_button(id, None, "Stop", &t).on_click(cx.listener(|this, _, _, cx| this.stop_list(cx))))),
                )
                .child(bar)
                .child(div().text_size(px(13.)).child("One at a time, with a pause between stories. Keep Fander open."))
                .into_any_element(),
        )
    }

    /// A list found by a search or on an author page; opens its page.
    pub(crate) fn list_card(&self, l: &ListSummary, id: impl Into<ElementId>, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let hover = t.edge_hover();
        let noun = match (l.list.site() == SearchSite::Wattpad, l.works == 1) {
            (true, true) => "story",
            (true, false) => "stories",
            (false, true) => "work",
            (false, false) => "works",
        };
        let mut meta = vec![l.list.kind().to_string(), short_site(l.list.site().name()).to_string()];
        if !l.owner.is_empty() && l.owner != l.name {
            meta.push(format!("by {}", l.owner));
        }
        let (list, name, owner) = (l.list.clone(), l.name.clone(), l.owner.clone());
        let author = matches!(l.list, ListRef::Author(_));
        card(&t)
            .id(id)
            .p_4()
            .flex()
            .items_center()
            .gap_4()
            .cursor_pointer()
            .border(t.edge().0)
            .border_color(t.edge().1)
            .hover(move |s| s.border_color(hover))
            .child(div().size(px(48.)).flex_none().rounded(t.r(14.)).flex().items_center().justify_center().bg(t.secondary_container).child(icon(if author { icon::USER } else { icon::FOLDER }, 24., t.on_secondary_container)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().font_family(t.title_font()).text_size(px(18.)).font_weight(FontWeight::BOLD).line_clamp(2).child(l.name.clone()))
                    .child(div().text_size(px(13.)).text_color(t.muted).truncate().child(meta.join(" · "))),
            )
            // AO3 doesn't count the works of subscribed series and authors (0).
            .when(l.works > 0, |d| d.child(div().flex_none().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(format!("{} {noun}", compact(l.works as i64)))))
            .on_click(cx.listener(move |this, _, _, cx| this.open_list(list.clone(), name.clone(), owner.clone(), cx)))
    }

    pub(crate) fn render_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let back = text_button("list-back", Some(icon::BACK), "Back", &t).on_click(cx.listener(|this, _, _, cx| {
            this.find.list = None;
            cx.notify();
        }));
        let v = self.find.list.as_ref().unwrap();
        let wattpad = v.list.site() == SearchSite::Wattpad;
        let url = v.list.url();
        let group = self.groups.iter().find(|g| g.source_url.as_deref() == Some(url.as_str())).map(|g| g.name.clone());
        let running_here = self.list_job.as_ref().is_some_and(|j| !j.finished && j.url == url);
        let busy_elsewhere = self.list_job.as_ref().is_some_and(|j| !j.finished && j.url != url);
        let (error, loading, empty, more, page, total) = (v.error.clone(), v.loading, v.works.is_empty(), v.has_more, v.page, v.total);
        let title = if v.name.is_empty() { v.list.kind().to_string() } else { v.name.clone() };
        let owner = v.owner.clone();
        let (kind, site) = (v.list.kind(), v.list.site());
        let site_name = site.name().to_string();
        let owner_link = if owner.is_empty() { None } else { self.author_links(&site_name, &owner, 15., "list-owner", cx) };
        let logged_out = !wattpad && self.ao3_cookie().is_none() && !sample();
        let user = self.ao3_user();
        let mine = personal(&v.list, user.as_deref());
        let empty_text = match &v.list {
            ListRef::MarkedForLater(_) | ListRef::History(_) => "Nothing here yet. AO3 keeps this list only while history is turned on in your AO3 preferences.",
            _ if total > 0 => "This list's works are hidden from guests or can't be downloaded.",
            _ => "Nothing in this list yet.",
        };
        let count = list_count(total, v.works.len(), more, wattpad);
        let refresh = (mine && !loading).then(|| {
            outlined_button("list-refresh", Some(icon::REFRESH), "Refresh", &t).on_click(cx.listener(|this, _, _, cx| {
                if let Some(v) = this.find.list.as_mut() {
                    (v.works, v.page, v.total, v.has_more) = (vec![], 0, 0, false);
                }
                this.load_list(cx);
            }))
        });
        let web = outlined_button("list-web", Some(icon::LINK), "Open in browser", &t).on_click({
            let url = url.clone();
            move |_, _, cx| cx.open_url(&url)
        });
        let works = v.works.clone();
        let cards: Vec<AnyElement> = works.iter().map(|w| self.result_card(w, cx).into_any_element()).collect();
        let progress = if running_here { self.list_progress("list-stop", cx) } else { None };
        let download = (!running_here).then(|| {
            let label = match &group {
                None => "Download all as a group".to_string(),
                Some(g) => format!("Download the rest into \"{g}\""),
            };
            // Nothing loaded (yet, or AO3 failed): nothing to download.
            let disabled = busy_elsewhere || empty;
            filled_button("list-download", Some(icon::DOWNLOAD), label, &t)
                .h(px(48.))
                .when(disabled, |b| b.opacity(0.5))
                .when(!disabled, |b| b.on_click(cx.listener(|this, _, _, cx| this.ask_download_list(cx))))
        });
        let note = if busy_elsewhere {
            self.list_job.as_ref().map(|j| format!("Another list is downloading (\"{}\"). One at a time keeps the sites happy.", j.name))
        } else if !running_here && group.is_some() {
            Some("Stories you already have are only added to the group, not downloaded again.".to_string())
        } else {
            None
        };
        div()
            .id("list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.find.scroll)
            .child(
                crate::widgets::page(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .w_full()
                        .max_w(px(840.))
                        .child(div().flex().ml(px(-12.)).child(back))
                        .child(div().flex().gap_2().child(badge(kind, t.secondary_container, t.on_secondary_container, &t)).child(badge(short_site(site.name()).to_string(), t.primary_container, t.on_primary_container, &t)))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_4()
                                .child(div().min_w_0().font_family(t.title_font()).text_size(px(30.)).font_weight(FontWeight::BOLD).line_height(relative(1.15)).child(title))
                                .child(div().flex().flex_wrap().gap_3().children(refresh).child(web)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_size(px(15.))
                                .text_color(t.muted)
                                .map(|d| match owner_link {
                                    Some(link) => d.child(link),
                                    None if !owner.is_empty() => d.child(format!("by {owner}")),
                                    None => d,
                                })
                                .when_some(count.filter(|_| page > 0), |d, c| d.when(!owner.is_empty(), |d| d.child("·")).child(c)),
                        )
                        .children(progress)
                        .when_some(download, |d, b| d.child(div().flex().child(b)))
                        .when_some(note, |d, n| d.child(div().text_size(px(13.)).text_color(t.muted).child(n)))
                        .when(logged_out, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(px(13.))
                                    .text_color(t.muted)
                                    .child("Logged out of AO3: it hides some works from guests.")
                                    .child(text_button("list-login", None, "Log in", &t).on_click(cx.listener(|this, _, _, cx| this.open_ao3(cx)))),
                            )
                        })
                        .child(div().flex().flex_col().gap_4().children(cards)) // own column, see render_author
                        .when_some(error, |d, msg| d.child(self.list_error("list-retry", msg, |this, cx| this.load_list(cx), cx)))
                        .when(loading, |d| d.children((0..if empty { 3usize } else { 1 }).map(|i| skeleton(("list-sk", i), relative(1.).into(), 200., 20., &t))))
                        .when(!loading && empty && page > 0, |d| d.child(div().text_size(px(14.)).text_color(t.muted).child(empty_text)))
                        .when(!loading && more, |d| {
                            d.child(div().flex().justify_center().child(outlined_button("list-more", None, "Load more", &t).on_click(cx.listener(|this, _, _, cx| this.load_list(cx)))))
                        }),
                ),
            )
            .child(scrollbar(&self.find.scroll, &t))
            .into_any_element()
    }
}

