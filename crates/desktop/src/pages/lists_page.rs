//! Lists: the user's AO3 lists (logged in), their own groups, and AO3's collections. AO3 lists
//! open in the list page (lists.rs) and a group opens as a shelf like the Library. A list, story or
//! author opened here stacks on this page, so Find keeps its own and Back comes back here.
//! Mark for later and Subscribe, shown wherever an AO3 story or author is, live here too.

use crate::assets::icon;
use crate::pages::find::AuthorView;
use crate::pages::groups::GroupDialog;
use crate::pages::lists::ListView;
use crate::widgets::*;
use crate::{Fander, Page, alpha};
use fander_core::source::{self, AuthorProfile, ListPage, ListRef, ListSummary, SearchPage, SearchSite, StoryInfo, UserLists};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ao3Act {
    Later,
    Subscribe,
}

pub struct ListsState {
    /// The group shown as a shelf; None shows the page.
    pub group: Option<i64>,
    /// The Subscriptions page (Stories, Series, Authors) is open.
    subs: bool,
    /// A page of the user's series, collections or subscribed series and authors (over `subs`).
    links: Option<LinksView>,
    /// The other page's open story, list and author while this one's show, and whose they are.
    parked: Parked,
    owner: Page,
    /// Where an open story's details came from: the Library or a group here.
    pub details_from: Page,
    /// Marked for later and subscribed as AO3 last answered (this session), by link; and the ones being asked.
    later: HashMap<String, bool>,
    subscribed: HashMap<String, bool>,
    busy: HashSet<(Ao3Act, String)>,
    /// The last id given to an opened list, author or links page (see `view_id`).
    last_view: u64,
}

impl Default for ListsState {
    fn default() -> Self {
        Self { group: None, subs: false, links: None, parked: Parked::default(), owner: Page::Find, details_from: Page::Library, later: HashMap::new(), subscribed: HashMap::new(), busy: HashSet::new(), last_view: 0 }
    }
}

#[derive(Default)]
struct Parked {
    open: Option<StoryInfo>,
    author: Option<AuthorView>,
    list: Option<ListView>,
    scroll: ScrollHandle,
}

struct LinksView {
    id: u64,
    kind: UserLists,
    items: Vec<ListSummary>,
    page: u32,
    has_more: bool,
    loading: bool,
    error: Option<String>,
}

/// AO3's answer when the saved log-in is missing or no longer works (see core's `mine`).
pub(crate) fn needs_login(error: &str) -> bool {
    error.contains("log-in has expired") || error.contains("Log in to AO3")
}

/// Lists that are only the logged-in user's: never kept by core, so Refresh asks AO3 again.
pub(crate) fn personal(list: &ListRef, user: Option<&str>) -> bool {
    match list {
        ListRef::MarkedForLater(_) | ListRef::History(_) | ListRef::Subscriptions(_) => true,
        ListRef::Bookmarks(name) => Some(name.as_str()) == user,
        _ => false,
    }
}

/// What Mark for later or Subscribe says once AO3 agreed (also when it already was so). `url` is a
/// story's link or an author's (`ListRef::Author`).
fn act_message(act: Ao3Act, on: bool, url: &str) -> String {
    match (act, on, ListRef::parse(url)) {
        (Ao3Act::Later, true, _) => "Marked for later on AO3.".into(),
        (Ao3Act::Later, false, _) => "Taken off Marked for later.".into(),
        (Ao3Act::Subscribe, true, Some(ListRef::Author(name))) => format!("Subscribed. AO3 emails you when {name} posts."),
        (Ao3Act::Subscribe, false, Some(ListRef::Author(name))) => format!("Unsubscribed from {name}."),
        (Ao3Act::Subscribe, true, _) => "Subscribed. AO3 emails you when this story updates.".into(),
        (Ao3Act::Subscribe, false, _) => "Unsubscribed from this story.".into(),
    }
}

/// "1.2k works" when the site counts the list; AO3 doesn't count the user's own lists, so then
/// only what is loaded once it is all there, and never "0 works".
pub(crate) fn list_count(total: u64, loaded: usize, has_more: bool, wattpad: bool) -> Option<String> {
    let n = if total > 0 { total } else if has_more { 0 } else { loaded as u64 };
    let noun = match (wattpad, n == 1) {
        (true, true) => "story",
        (true, false) => "stories",
        (false, true) => "work",
        (false, false) => "works",
    };
    (n > 0).then(|| format!("{} {noun}", compact(n as i64)))
}

/// Debug builds only: FANDER_DEV_SAMPLE shows the logged-in screens with invented data and asks AO3 nothing.
#[cfg(debug_assertions)]
pub(crate) fn sample() -> bool {
    std::env::var_os("FANDER_DEV_SAMPLE").is_some()
}
#[cfg(not(debug_assertions))]
pub(crate) const fn sample() -> bool {
    false
}

// What the pages ask AO3, in one place so sample mode can answer instead.
pub(crate) fn fetch_list(list: &ListRef, page: u32, cookie: Option<&str>, user: Option<&str>) -> anyhow::Result<ListPage> {
    #[cfg(debug_assertions)]
    if sample() {
        return dev::list(list, page);
    }
    source::list_works(list, page, cookie, user)
}
pub(crate) fn fetch_author_works(site: SearchSite, name: &str, page: u32, cookie: Option<&str>) -> anyhow::Result<SearchPage> {
    #[cfg(debug_assertions)]
    if sample() {
        return Ok(dev::list(&ListRef::Author(name.into()), page)?.page);
    }
    source::author_works(site, name, page, cookie)
}
pub(crate) fn fetch_author_lists(site: SearchSite, name: &str, cookie: Option<&str>) -> anyhow::Result<Vec<ListSummary>> {
    #[cfg(debug_assertions)]
    if sample() {
        return Ok(dev::links(UserLists::Series).into_iter().take(1).collect());
    }
    source::author_lists(site, name, cookie)
}
pub(crate) fn fetch_profile(name: &str, cookie: Option<&str>) -> anyhow::Result<AuthorProfile> {
    #[cfg(debug_assertions)]
    if sample() {
        return Ok(dev::profile(name));
    }
    source::author_profile(name, cookie)
}
fn fetch_links(user: &str, kind: UserLists, page: u32, cookie: Option<&str>) -> anyhow::Result<(Vec<ListSummary>, bool)> {
    #[cfg(debug_assertions)]
    if sample() {
        return dev::expired().map(|()| (dev::links(kind), false));
    }
    source::user_lists(user, kind, page, cookie)
}
fn send_act(act: Ao3Act, url: &str, cookie: &str, on: bool) -> anyhow::Result<bool> {
    #[cfg(debug_assertions)]
    if sample() {
        std::thread::sleep(std::time::Duration::from_millis(700));
        return Ok(true);
    }
    match act {
        Ao3Act::Later => source::ao3_mark_for_later(url, cookie, on),
        Ao3Act::Subscribe => source::ao3_subscribe(url, cookie, on),
    }
}

impl Fander {
    /// The logged-in AO3 user's name; None when logged out (or a pasted log-in never said who).
    pub(crate) fn ao3_user(&self) -> Option<String> {
        if sample() {
            return Some("sample_reader".into());
        }
        let user = self.lib.lock().unwrap().setting("ao3_user").filter(|u| !u.trim().is_empty())?;
        self.ao3_cookie().map(|_| user)
    }

    /// Lists, stories and authors stack on Find or on Lists: going to the other one swaps them.
    pub(crate) fn switch_stack(&mut self, page: Page) {
        if !matches!(page, Page::Find | Page::Lists) || page == self.lists.owner {
            return;
        }
        let (f, p) = (&mut self.find, &mut self.lists.parked);
        std::mem::swap(&mut f.open, &mut p.open);
        std::mem::swap(&mut f.author, &mut p.author);
        std::mem::swap(&mut f.list, &mut p.list);
        std::mem::swap(&mut f.scroll, &mut p.scroll);
        self.lists.owner = page;
    }

    /// A new id for an opened list, author or links page.
    pub(crate) fn view_id(&mut self) -> u64 {
        self.lists.last_view += 1;
        self.lists.last_view
    }

    /// The list page `id`, on Find or on Lists: the user may have switched page while it loaded.
    pub(crate) fn list_view(&mut self, id: u64) -> Option<&mut ListView> {
        [self.find.list.as_mut(), self.lists.parked.list.as_mut()].into_iter().flatten().find(|v| v.id == id)
    }

    /// The author page `id`, on Find or on Lists.
    pub(crate) fn author_view(&mut self, id: u64) -> Option<&mut AuthorView> {
        [self.find.author.as_mut(), self.lists.parked.author.as_mut()].into_iter().flatten().find(|a| a.id == id)
    }

    /// Forgets what the AO3 account showed (on log-in, log-out and a pasted session): Mark for
    /// later, Subscribe, kudos and bookmark states, the user's own lists in either stack, the
    /// Subscriptions and links pages, and the states carried by an open story or author page.
    pub(crate) fn forget_ao3_account(&mut self) {
        self.lists.later.clear();
        self.lists.subscribed.clear();
        self.kudos_left.clear();
        self.bookmarked.clear();
        self.lists.links = None;
        self.lists.subs = false;
        let (f, p) = (&mut self.find, &mut self.lists.parked);
        for list in [&mut f.list, &mut p.list] {
            // Bookmarks lists too: they mark the account's own as saved.
            if list.as_ref().is_some_and(|v| matches!(v.list, ListRef::MarkedForLater(_) | ListRef::History(_) | ListRef::Subscriptions(_) | ListRef::Bookmarks(_))) {
                *list = None;
            }
        }
        for w in [&mut f.open, &mut p.open].into_iter().flatten() {
            (w.marked_for_later, w.bookmarked, w.subscribed) = (None, None, None);
        }
        for a in [&mut f.author, &mut p.author].into_iter().flatten() {
            if let Some(profile) = a.profile.as_mut() {
                profile.subscribed = None;
            }
        }
    }

    /// Where a list or author opens: here on Lists, else on Find.
    pub(crate) fn stack_page(&self) -> Page {
        if self.page == Page::Lists { Page::Lists } else { Page::Find }
    }

    /// Opens a group's shelf (from anywhere).
    pub(crate) fn open_group(&mut self, id: Option<i64>, cx: &mut Context<Self>) {
        self.lists.group = id;
        self.search.update(cx, |i, cx| i.set_text("", cx));
        self.shelf.picked.clear();
        self.library_scroll.set_offset(point(px(0.), px(0.)));
        self.go(Page::Lists, cx);
    }

    fn open_links(&mut self, kind: UserLists, cx: &mut Context<Self>) {
        self.find.list = None;
        let id = self.view_id();
        self.lists.links = Some(LinksView { id, kind, items: vec![], page: 0, has_more: false, loading: false, error: None });
        self.scroll("links").set_offset(point(px(0.), px(0.)));
        self.load_links(cx);
    }

    /// The next page of the open series, collections or subscriptions.
    fn load_links(&mut self, cx: &mut Context<Self>) {
        let Some(user) = self.ao3_user() else { return };
        let Some(v) = self.lists.links.as_mut().filter(|v| !v.loading) else { return };
        v.loading = true;
        v.error = None;
        let (id, kind, page, cookie) = (v.id, v.kind, v.page + 1, self.ao3_cookie());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { fetch_links(&user, kind, page, cookie.as_deref()) }).await;
            this.update(cx, |this, cx| {
                let Some(v) = this.lists.links.as_mut().filter(|v| v.id == id) else { return };
                v.loading = false;
                match res {
                    Ok((items, more)) => {
                        v.page = page;
                        v.has_more = more;
                        v.items.extend(items);
                    }
                    Err(e) => v.error = Some(format!("{e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Marks an AO3 story for later or subscribes to a story or author (`on` false undoes it).
    pub(crate) fn ao3_act(&mut self, act: Ao3Act, url: String, on: bool, cx: &mut Context<Self>) {
        let cookie = self.ao3_cookie();
        if cookie.is_none() && !sample() {
            let msg = if act == Ao3Act::Later { "Log in to AO3 in Settings to mark stories for later." } else { "Log in to AO3 in Settings to subscribe." };
            return self.notify_user(msg, Tone::Warn, cx);
        }
        let key = (act, url.clone());
        if !self.lists.busy.insert(key.clone()) {
            return;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { send_act(act, &url, cookie.as_deref().unwrap_or_default(), on) }).await;
            this.update(cx, |this, cx| {
                this.lists.busy.remove(&key);
                match res {
                    // False only means it already was so.
                    Ok(_) => {
                        let msg = act_message(act, on, &key.1);
                        let known = if act == Ao3Act::Later { &mut this.lists.later } else { &mut this.lists.subscribed };
                        known.insert(key.1, on);
                        this.notify_user(msg, Tone::Success, cx);
                    }
                    Err(e) => this.notify_user(format!("{e:#}"), Tone::Error, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Marked for later / subscribed: this session's answer, else what the page said (`known`).
    pub(crate) fn ao3_state(&self, act: Ao3Act, url: &str, known: Option<bool>) -> bool {
        let map = if act == Ao3Act::Later { &self.lists.later } else { &self.lists.subscribed };
        map.get(url).copied().or(known).unwrap_or(false)
    }

    pub(crate) fn ao3_busy(&self, act: Ao3Act, url: &str) -> bool {
        self.lists.busy.contains(&(act, url.to_string()))
    }

    /// "Mark for later" / "Marked for later" or "Subscribe" / "Subscribed"; pressing again undoes it.
    pub(crate) fn ao3_button(&self, act: Ao3Act, url: &str, known: Option<bool>, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let on = self.ao3_state(act, url, known);
        let busy = self.ao3_busy(act, url);
        let (ic, label) = match (act, on) {
            (Ao3Act::Later, false) => (icon::LATER, "Mark for later"),
            (Ao3Act::Later, true) => (icon::LATER_FILL, "Marked for later"),
            (Ao3Act::Subscribe, false) => (icon::BELL, "Subscribe"),
            (Ao3Act::Subscribe, true) => (icon::BELL_FILL, "Subscribed"),
        };
        let id = SharedString::from(format!("ao3-{}-{url}", if act == Ao3Act::Later { "later" } else { "sub" }));
        let ic = (!busy).then_some(ic);
        let (button, fg) = if on { (tonal_button(id.clone(), ic, label, &t), t.on_secondary_container) } else { (outlined_button(id.clone(), ic, label, &t), t.primary) };
        let url = url.to_string();
        button
            .when(busy, |b| b.opacity(0.7).pl_4().child(spinner(SharedString::from(format!("{id}-spin")), 18., fg, &t)))
            .when(!busy, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.ao3_act(act, url.clone(), !on, cx);
                }))
            })
            .into_any_element()
    }

    /// Both buttons for an AO3 story (`known`: marked, subscribed, as its page said); none for other sites.
    pub(crate) fn story_ao3_buttons(&self, url: &str, known: (Option<bool>, Option<bool>), cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !url.starts_with("https://archiveofourown.org/works/") {
            return vec![];
        }
        vec![self.ao3_button(Ao3Act::Later, url, known.0, cx), self.ao3_button(Ao3Act::Subscribe, url, known.1, cx)]
    }

    /// A clickable row of the page's cards: icon, title, a muted line, then `trailing` and a chevron.
    fn lists_row(&self, id: impl Into<ElementId>, ic: &'static str, title: impl Into<SharedString>, sub: Option<String>, trailing: Option<AnyElement>) -> Stateful<Div> {
        let t = self.theme;
        let hover = alpha(t.text, 0.05);
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_4()
            .px_3()
            .py_2()
            .rounded(t.r(14.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(div().size(px(40.)).flex_none().rounded(t.r(12.)).flex().items_center().justify_center().bg(t.secondary_container).child(icon(ic, 20., t.on_secondary_container)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).truncate().child(title.into()))
                    .when_some(sub, |d, s| d.child(div().text_size(px(13.)).text_color(t.muted).truncate().child(s))),
            )
            .children(trailing)
            .child(icon(icon::CHEVRON_RIGHT, 18., t.muted))
    }

    pub(crate) fn render_lists(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(stacked) = self.render_stack(cx) {
            return stacked;
        }
        if self.lists.links.is_some() {
            return self.render_links(cx);
        }
        if self.lists.subs {
            return self.render_subscriptions(cx);
        }
        if let Some(g) = self.lists.group.and_then(|id| self.groups.iter().find(|g| g.id == id)).cloned() {
            return self.render_shelf(Some(g), cx).into_any_element();
        }
        let t = self.theme;
        let user = self.ao3_user();
        let ao3 = match user.clone() {
            Some(user) => {
                let open = |list: ListRef| move |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| this.open_list(list.clone(), String::new(), String::new(), cx);
                let links = |kind: UserLists| move |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| this.open_links(kind, cx);
                let rows = vec![
                    self.lists_row("my-bookmarks", icon::BOOKMARK, "Bookmarks", None, None).on_click(cx.listener(open(ListRef::Bookmarks(user.clone())))),
                    self.lists_row("my-later", icon::LATER, "Marked for later", None, None).on_click(cx.listener(open(ListRef::MarkedForLater(user.clone())))),
                    self.lists_row("my-history", icon::HISTORY, "History", None, None).on_click(cx.listener(open(ListRef::History(user.clone())))),
                    self.lists_row("my-subs", icon::BELL, "Subscriptions", None, None).on_click(cx.listener(|this, _, _, cx| {
                        this.lists.subs = true;
                        cx.notify();
                    })),
                    self.lists_row("my-collections", icon::FOLDER, "Collections", None, None).on_click(cx.listener(links(UserLists::Collections))),
                    self.lists_row("my-series", icon::CONTENTS, "Series", None, None).on_click(cx.listener(links(UserLists::Series))),
                    self.lists_row("my-profile", icon::USER, "Your profile", None, None).on_click(cx.listener(move |this, _, _, cx| this.open_author(SearchSite::Ao3, user.clone(), cx))),
                ];
                card(&t).p_2().flex().flex_col().children(rows).into_any_element()
            }
            None => card(&t)
                .p_6()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_5()
                .child(icon(icon::USER, 28., t.primary))
                .child(div().flex_1().min_w(px(240.)).text_size(px(15.)).child("Log in to AO3 to see your bookmarks, history and subscriptions here."))
                .child(filled_button("lists-login", Some(icon::USER), "Log in", &t).on_click(cx.listener(|this, _, _, cx| this.open_ao3(cx))))
                .into_any_element(),
        };
        let groups = if self.groups.is_empty() {
            div().text_size(px(14.)).text_color(t.muted).child("Groups are your own shelves. Put a story in as many as you like.").into_any_element()
        } else {
            let rows: Vec<AnyElement> = self
                .groups
                .iter()
                .map(|g| {
                    let id = g.id;
                    let n = g.books.len();
                    let actions = div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .child(text_button(("grp-add", id as usize), Some(icon::PLUS), "Add stories", &t).on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.open_group_dialog(GroupDialog::Add(id), cx);
                        })))
                        .child(text_button(("grp-rename", id as usize), None, "Rename", &t).on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.open_group_dialog(GroupDialog::Rename(id), cx);
                        })))
                        .child(icon_button(("grp-delete", id as usize), icon::TRASH, &t).tooltip(|_, cx| cx.new(|_| crate::pages::library::Tip("Delete group")).into()).on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.delete_group(id, cx);
                        })));
                    self.lists_row(("grp-open", id as usize), icon::FOLDER, g.name.clone(), Some(format!("{n} {}", if n == 1 { "story" } else { "stories" })), Some(actions.into_any_element()))
                        .on_click(cx.listener(move |this, _, _, cx| this.open_group(Some(id), cx)))
                        .into_any_element()
                })
                .collect();
            card(&t).p_2().flex().flex_col().children(rows).into_any_element()
        };
        let more = card(&t).p_2().child(self.lists_row("lists-collections", icon::SEARCH, "Search AO3 collections", None, None).on_click(cx.listener(|this, _, _, cx| this.open_find_lists(cx))));
        let heading = |title: &'static str, right: Option<AnyElement>| div().flex().items_center().justify_between().gap_4().min_h(px(40.)).child(section_heading(title, &t)).children(right);
        let scroll = self.scroll("lists");
        div()
            .id("lists")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(page(
                div()
                    .flex()
                    .flex_col()
                    .gap_8()
                    .w_full()
                    .max_w(px(840.))
                    .child(large_title("Lists", &t))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(heading("Your AO3", None))
                            .child(ao3),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(heading(
                                "Your groups",
                                Some(text_button("groups-new", Some(icon::PLUS), "New group", &t).on_click(cx.listener(|this, _, _, cx| this.open_group_dialog(GroupDialog::New(vec![]), cx))).into_any_element()),
                            ))
                            .child(groups),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(heading("More lists", None))
                            .child(more)
                            .child(div().text_size(px(13.)).text_color(t.muted).child("Have a link to a collection, series or bookmarks page? Paste it in Find stories to open it here.")),
                    ),
            ))
            .child(scrollbar(&scroll, &t))
            .into_any_element()
    }

    /// Subscriptions: the stories (a list of works), series and authors the user follows.
    fn render_subscriptions(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let Some(user) = self.ao3_user() else {
            self.lists.subs = false;
            return self.render_lists(cx);
        };
        let back = text_button("subs-back", Some(icon::BACK), "Lists", &t).on_click(cx.listener(|this, _, _, cx| {
            this.lists.subs = false;
            cx.notify();
        }));
        let rows = vec![
            self.lists_row("subs-stories", icon::BOOK, "Stories", None, None)
                .on_click(cx.listener(move |this, _, _, cx| this.open_list(ListRef::Subscriptions(user.clone()), "Subscriptions".into(), String::new(), cx))),
            self.lists_row("subs-series", icon::CONTENTS, "Series", None, None).on_click(cx.listener(|this, _, _, cx| this.open_links(UserLists::SubscribedSeries, cx))),
            self.lists_row("subs-authors", icon::USER, "Authors", None, None).on_click(cx.listener(|this, _, _, cx| this.open_links(UserLists::SubscribedAuthors, cx))),
        ];
        let scroll = self.scroll("subs");
        div()
            .id("subs")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(page(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w_full()
                    .max_w(px(840.))
                    .child(div().flex().ml(px(-12.)).child(back))
                    .child(large_title("Subscriptions", &t))
                    .child(card(&t).p_2().flex().flex_col().children(rows)),
            ))
            .child(scrollbar(&scroll, &t))
            .into_any_element()
    }

    /// The error box of the list pages: Try again, and Log in when AO3 wants the log-in again.
    pub(crate) fn list_error(&self, id: &'static str, msg: String, retry: fn(&mut Self, &mut Context<Self>), cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let login = needs_login(&msg);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            .p_5()
            .rounded(t.r(20.))
            .bg(t.danger_container)
            .text_color(t.on_danger_container)
            .child(icon(icon::WARNING, 22., t.on_danger_container))
            .child(div().flex_1().min_w(px(200.)).text_size(px(14.)).child(msg))
            .when(login, |d| d.child(filled_button((id, 1usize), Some(icon::USER), "Log in", &t).on_click(cx.listener(|this, _, _, cx| this.open_ao3(cx)))))
            .child(tonal_button((id, 0usize), Some(icon::REFRESH), "Try again", &t).on_click(cx.listener(move |this, _, _, cx| retry(this, cx))))
    }

    fn render_links(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let back = text_button("links-back", Some(icon::BACK), if self.lists.subs { "Subscriptions" } else { "Lists" }, &t).on_click(cx.listener(|this, _, _, cx| {
            this.lists.links = None;
            cx.notify();
        }));
        let v = self.lists.links.as_ref().unwrap();
        let kind = v.kind;
        let (title, empty_text, mine) = match kind {
            UserLists::Collections => ("Collections", "You don't run any collections with works in them yet.", false),
            UserLists::Series => ("Series", "You haven't made any series yet.", false),
            UserLists::SubscribedSeries => ("Subscribed series", "You don't subscribe to any series yet.", true),
            UserLists::SubscribedAuthors => ("Subscribed authors", "You don't subscribe to any authors yet.", true),
        };
        let (error, loading, empty, more, asked) = (v.error.clone(), v.loading, v.items.is_empty(), v.has_more, v.page > 0);
        let items = v.items.clone();
        let cards: Vec<AnyElement> = items.iter().enumerate().map(|(i, l)| self.list_card(l, ("links-card", i), cx).into_any_element()).collect();
        let refresh = (mine && !loading).then(|| {
            outlined_button("links-refresh", Some(icon::REFRESH), "Refresh", &t).on_click(cx.listener(move |this, _, _, cx| this.open_links(kind, cx)))
        });
        let scroll = self.scroll("links");
        div()
            .id("links")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(page(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w_full()
                    .max_w(px(840.))
                    .child(div().flex().ml(px(-12.)).child(back))
                    .child(div().flex().flex_wrap().items_center().justify_between().gap_4().child(div().font_family(t.title_font()).text_size(px(30.)).font_weight(FontWeight::BOLD).child(title)).children(refresh))
                    .child(div().flex().flex_col().gap_3().children(cards))
                    .when_some(error, |d, msg| d.child(self.list_error("links-retry", msg, |this, cx| this.load_links(cx), cx)))
                    .when(loading, |d| d.children((0..if empty { 3usize } else { 1 }).map(|i| skeleton(("links-sk", i), relative(1.).into(), 80., 20., &t))))
                    .when(!loading && empty && asked, |d| d.child(div().text_size(px(14.)).text_color(t.muted).child(empty_text)))
                    .when(!loading && more, |d| {
                        d.child(div().flex().justify_center().child(outlined_button("links-more", None, "Load more", &t).on_click(cx.listener(|this, _, _, cx| this.load_links(cx)))))
                    }),
            ))
            .child(scrollbar(&scroll, &t))
            .into_any_element()
    }
}

#[cfg(debug_assertions)]
impl Fander {
    /// FANDER_DEV_PAGE=lists… (with FANDER_DEV_SAMPLE for the logged-in ones): open one screen.
    pub(crate) fn dev_lists_page(&mut self, page: &str, cx: &mut Context<Self>) {
        let user = self.ao3_user().unwrap_or_default();
        self.go(Page::Lists, cx);
        match page {
            "lists-later" => self.open_list(ListRef::MarkedForLater(user), String::new(), String::new(), cx),
            "lists-history" => self.open_list(ListRef::History(user), String::new(), String::new(), cx),
            "lists-bookmarks" => self.open_list(ListRef::Bookmarks(user), String::new(), String::new(), cx),
            "lists-subs" => self.lists.subs = true,
            "lists-subs-stories" => {
                self.lists.subs = true;
                self.open_list(ListRef::Subscriptions(user), "Subscriptions".into(), String::new(), cx);
            }
            "lists-subs-authors" => {
                self.lists.subs = true;
                self.open_links(UserLists::SubscribedAuthors, cx);
            }
            "lists-collections" => self.open_links(UserLists::Collections, cx),
            "lists-group" => self.open_group(self.groups.first().map(|g| g.id), cx),
            "lists-author" => self.open_author(SearchSite::Ao3, "quietfern".into(), cx),
            "lists-profile" => self.open_author(SearchSite::Ao3, user, cx),
            // A library story from "AO3": its details with Mark for later and Subscribe.
            // …-marked: Mark for later and Subscribe pressed (busy, then done); …-forget: then the
            // account is forgotten (as on log-out), so both read "Mark for later" and "Subscribe" again.
            "lists-details" | "lists-details-marked" | "lists-details-forget" => {
                if let Some(b) = self.books.iter().find(|b| b.source_url.is_some()).cloned() {
                    self.go(Page::Library, cx);
                    self.go(Page::Details(b.id), cx);
                    if page != "lists-details" {
                        let url = b.source_url.unwrap_or_default();
                        self.ao3_act(Ao3Act::Later, url.clone(), true, cx);
                        self.ao3_act(Ao3Act::Subscribe, url, true, cx);
                    }
                    if page.ends_with("forget") {
                        self.dev_after(1500, |this, _| this.forget_ao3_account(), cx);
                    }
                }
            }
            // Marked for later open on Lists, then the account forgotten: Lists shows its page again.
            "lists-later-forget" => {
                self.open_list(ListRef::MarkedForLater(user), String::new(), String::new(), cx);
                self.dev_after(1500, |this, _| this.forget_ao3_account(), cx);
            }
            // Marked for later (or an author) opened on Lists, then Find stories before AO3 answers,
            // then back to Lists: the answer must have reached the parked page.
            "lists-switch" | "lists-switch-author" => {
                if page == "lists-switch" {
                    self.open_list(ListRef::MarkedForLater(user), String::new(), String::new(), cx);
                } else {
                    self.open_author(SearchSite::Ao3, "quietfern".into(), cx);
                }
                self.go(Page::Find, cx);
                self.dev_after(1500, |this, cx| this.go(Page::Lists, cx), cx);
            }
            _ => {}
        }
    }

    fn dev_after(&mut self, ms: u64, f: impl FnOnce(&mut Self, &mut Context<Self>) + 'static, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(ms)).await;
            this.update(cx, |this, cx| {
                f(this, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// Invented sample data for FANDER_DEV_SAMPLE (debug builds only): nothing here is a real work.
#[cfg(debug_assertions)]
pub(crate) mod dev {
    use super::*;
    use fander_core::library::{Incoming, Library, Meta};

    /// FANDER_DEV_SAMPLE=expired: the user's lists answer as if the log-in had expired.
    pub fn expired() -> anyhow::Result<()> {
        match std::env::var("FANDER_DEV_SAMPLE").as_deref() {
            Ok("expired") => anyhow::bail!("Your AO3 log-in has expired. Log in again in Settings."),
            _ => Ok(()),
        }
    }

    const TITLES: [(&str, &str, &str); 6] = [
        ("The Lantern Keeper's Apprentice", "quietfern", "Original Work"),
        ("Salt and Starlight", "harbourlights", "Original Work"),
        ("A Map of Small Kindnesses", "quietfern", "Original Work"),
        ("Every Tuesday at the Laundromat", "mossandmoth", "Original Work"),
        ("Where the River Bends Twice", "inkwell_owl", "Original Work"),
        ("Notes Left in Library Books", "harbourlights", "Original Work"),
    ];

    fn work(i: usize, subscribed_only: bool) -> StoryInfo {
        let (title, author, fandom) = TITLES[i % TITLES.len()];
        let mut w = StoryInfo::default();
        w.url = format!("https://archiveofourown.org/works/{}", 900_000_001 + i);
        w.site = "Archive of Our Own".into();
        w.title = title.into();
        w.author = author.into();
        if subscribed_only {
            w.subscribed = Some(true);
            return w;
        }
        w.fandoms = vec![fandom.into()];
        w.summary = "An invented story used to preview Fander's screens. Two neighbours trade letters through a crack in the garden wall.".into();
        w.tags = vec!["Slow Burn".into(), "Found Family".into(), "Fluff".into(), "Letters".into()];
        w.rating = if i % 2 == 0 { "General Audiences".into() } else { "Teen And Up Audiences".into() };
        w.words = 4_200 + 7_300 * i as u64;
        w.chapters = format!("{}/{}", 1 + i, if i % 3 == 0 { "?".to_string() } else { (1 + i).to_string() });
        w.status = if i % 3 == 0 { "In progress".into() } else { "Complete".into() };
        w.likes = 120 * (i as u64 + 1);
        w.reads = 2_400 * (i as u64 + 1);
        w.updated = format!("2026-1{}-0{}", i % 3, 1 + i % 9);
        w
    }

    pub fn list(list: &ListRef, page: u32) -> anyhow::Result<ListPage> {
        if super::personal(list, Some("sample_reader")) {
            expired()?;
        }
        let empty = matches!(list, ListRef::History(_));
        let subs = matches!(list, ListRef::Subscriptions(_));
        let n = if empty { 0 } else { 6 };
        let works: Vec<StoryInfo> = (0..n).map(|i| work(i + (page as usize - 1) * 6, subs)).collect();
        let (name, owner) = match list {
            ListRef::Bookmarks(u) => (format!("Bookmarks by {u}"), u.clone()),
            ListRef::Series(_) => ("Letters Through the Wall".to_string(), "quietfern".to_string()),
            ListRef::Collection(_) => ("Cosy Winter Exchange 2026".to_string(), "mossandmoth".to_string()),
            l => (l.kind().to_string(), String::new()),
        };
        // AO3 doesn't count the user's own lists, nor (here) bookmarks, to show both kinds.
        let total = if matches!(list, ListRef::MarkedForLater(_) | ListRef::History(_) | ListRef::Subscriptions(_) | ListRef::Bookmarks(_)) { 0 } else { 14 };
        let mut found = SearchPage::default();
        found.works = works;
        found.total = total;
        found.has_more = !empty && page < 2;
        Ok(ListPage { name, owner, page: found, subscribed: None })
    }

    pub fn links(kind: UserLists) -> Vec<ListSummary> {
        let list = |list: ListRef, name: &str, owner: &str, works: u64| ListSummary { list, name: name.into(), owner: owner.into(), works };
        match kind {
            UserLists::Series => vec![list(ListRef::Series(900_001), "Letters Through the Wall", "quietfern", 3), list(ListRef::Series(900_002), "Harbour Town Stories", "harbourlights", 5)],
            UserLists::Collections => vec![list(ListRef::Collection("cosy_winter_2026".into()), "Cosy Winter Exchange 2026", "mossandmoth", 42)],
            UserLists::SubscribedSeries => vec![list(ListRef::Series(900_002), "Harbour Town Stories", "harbourlights", 0)],
            UserLists::SubscribedAuthors => ["quietfern", "inkwell_owl", "mossandmoth"].into_iter().map(|a| list(ListRef::Author(a.into()), a, "", 0)).collect(),
        }
    }

    pub fn profile(name: &str) -> AuthorProfile {
        AuthorProfile {
            user: name.into(),
            title: String::new(),
            bio: "I write small, warm stories about ordinary people: neighbours, night-shift workers, librarians who know too much.\n\nUpdates are slow but they always come. Comments make my week, and I answer every one of them, even if it takes me a while.\n\nThis profile is invented, for previewing the app.".into(),
            subscribed: Some(false),
        }
    }

    /// An empty throwaway library gets six invented stories (the four newest from "AO3") and two groups.
    pub fn seed(lib: &Library) {
        if !lib.list().is_ok_and(|b| b.is_empty()) {
            return;
        }
        let mut ids = vec![];
        for i in 0..6 {
            let w = work(i, false);
            let meta = Meta {
                title: w.title.clone(),
                author: w.author.clone(),
                site: if i >= 2 { w.site.clone() } else { "Imported".into() },
                summary: w.summary.clone(),
                fandoms: w.fandoms.clone(),
                tags: w.tags.clone(),
                rating: w.rating.clone(),
                status: w.status.clone(),
                words: w.words as i64,
                chapters: 1 + i as i64,
                ..Default::default()
            };
            let url = (i >= 2).then(|| w.url.clone());
            if let Ok(id) = lib.add(Incoming::from_parts(format!("{}\n\nOnce upon a time.", w.title).into_bytes(), "txt", url, meta)) {
                ids.push(id);
            }
        }
        for (name, books) in [("Comfort reads", &ids[..ids.len().min(3)]), ("Long ones", &ids[ids.len().min(3)..])] {
            if let Ok(g) = lib.create_group(name, None) {
                for b in books {
                    let _ = lib.add_to_group(g, *b);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn expired_log_ins_offer_logging_in() {
        assert!(needs_login("Your AO3 log-in has expired. Log in again in Settings."));
        assert!(needs_login("Log in to AO3 in Settings first."));
        assert!(!needs_login("AO3 is busy. Try again in a minute."));
    }

    #[::core::prelude::v1::test]
    fn uncounted_lists_never_say_zero() {
        assert_eq!(list_count(1200, 20, true, false).as_deref(), Some("1.2k works"));
        assert_eq!(list_count(0, 20, true, false), None, "more to load: unknown");
        assert_eq!(list_count(0, 3, false, false).as_deref(), Some("3 works"), "all loaded");
        assert_eq!(list_count(0, 0, false, true), None);
        assert_eq!(act_message(Ao3Act::Subscribe, false, &ListRef::Author("quietfern".into()).url()), "Unsubscribed from quietfern.");
        assert_eq!(act_message(Ao3Act::Subscribe, true, "https://archiveofourown.org/works/1"), "Subscribed. AO3 emails you when this story updates.");
    }

    #[::core::prelude::v1::test]
    fn only_the_users_own_lists_refresh() {
        let me = Some("me");
        assert!(personal(&ListRef::History("me".into()), me));
        assert!(personal(&ListRef::Bookmarks("me".into()), me));
        assert!(!personal(&ListRef::Bookmarks("someone".into()), me));
        assert!(!personal(&ListRef::Series(1), me));
    }
}
