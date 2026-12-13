//! Find stories: search AO3 and Wattpad at once without leaving the app, or paste a story's link
//! to add it (see download.rs). Results from every site go into one mixed list as they arrive,
//! each card saying where it came from; they are added through the usual background download (Activity).

use crate::assets::icon;
use crate::input::{Changed, Submit, TextInput};
use crate::widgets::*;
use crate::pages::details::details_view;
use crate::pages::library::story_card;
use crate::{Fander, alpha};
use fander_core::library::{Library, Meta};
use fander_core::source::{self, CROSSOVERS, LANGUAGES, LENGTHS, RATINGS, SORTS, Search, SearchSite, StoryInfo, TagKind};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct FindState {
    pub(crate) words: Entity<TextInput>,
    /// Fandom, relationship, character and tag pickers, in `TAG_FIELDS` order.
    tags: Vec<TagField>,
    /// The picked fandoms (as searched) and their most-used tags; None inside while AO3 is asked.
    popular: Option<(String, Option<source::PopularTags>)>,
    rating: &'static str,
    complete: bool,
    sort: &'static str,
    /// Phase-5 filters: an AO3 code of `LANGUAGES`, a range of `LENGTHS`, a value of `CROSSOVERS`.
    language: &'static str,
    length: &'static str,
    crossover: &'static str,
    /// Authors and summary words to hide, comma-separated (remembered between runs).
    hide_authors: Entity<TextInput>,
    hide_words: Entity<TextInput>,
    /// "More filters" shown.
    more: bool,
    /// Websites to search (remembered between runs).
    sites: Vec<SearchSite>,
    /// The search the results belong to; None before the first one.
    query: Option<Search>,
    /// Bumped per search, so answers to an older one are dropped.
    round: usize,
    started: Instant,
    /// One per searched site, the ones still searching last.
    results: Vec<SiteResults>,
    /// Show only one site's results; None shows them all, mixed.
    only: Option<SearchSite>,
    /// The mixed list: (site, index into its works), in display order.
    merged: Vec<(SearchSite, usize)>,
    /// `merged` up to here no longer moves; after it, the pages answering within SETTLE of the
    /// last request, interleaved.
    fixed: usize,
    group: Vec<(SearchSite, std::ops::Range<usize>)>,
    /// The result shown full page.
    open: Option<StoryInfo>,
    scroll: ScrollHandle,
}

/// A tag box: the user types, AO3 suggests its own tag names, picked ones become chips. Only
/// picked names go into a search, since AO3 matches tag names exactly.
struct TagField {
    kind: TagKind,
    label: &'static str,
    input: Entity<TextInput>,
    picked: Vec<String>,
    suggestions: Vec<String>,
    /// Waiting for AO3's answer to what is typed.
    busy: bool,
    /// AO3 didn't answer: what is typed may then be added as it is.
    failed: Option<String>,
}

const TAG_FIELDS: [(TagKind, &str, &str); 5] = [
    (TagKind::Fandom, "Fandom", "Type to pick, e.g. Naruto"),
    (TagKind::Relationship, "Relationship", "Type to pick, e.g. Kakashi/Iruka"),
    (TagKind::Character, "Characters", "Type to pick, e.g. Tenten"),
    (TagKind::Freeform, "Tags", "Type to pick, e.g. Slow Burn"),
    (TagKind::Any, "Leave out", "Tags to leave out, e.g. Major Character Death"),
];
const HIDE_AUTHORS_SETTING: &str = "search_hide_authors";
const HIDE_WORDS_SETTING: &str = "search_hide_words";
/// Pause in typing before asking AO3.
const TYPING_PAUSE: Duration = Duration::from_millis(350);

struct SiteResults {
    site: SearchSite,
    works: Vec<StoryInfo>,
    total: u64,
    page: u32,
    has_more: bool,
    loading: bool,
    error: Option<String>,
    /// Works the user's own filters hid, over all loaded pages.
    hidden: u64,
}

const SITES_SETTING: &str = "search_sites";
/// Answers this quick are interleaved with each other; later ones go below what is being read.
const SETTLE: Duration = Duration::from_secs(3);

impl FindState {
    pub fn new(lib: &Library, cx: &mut Context<Fander>) -> Self {
        let field = |hint: &str, ic: Option<&'static str>, cx: &mut Context<Fander>| {
            let input = cx.new(|cx| {
                let i = TextInput::new(hint, cx);
                if let Some(ic) = ic { i.leading(ic) } else { i }
            });
            cx.subscribe(&input, |this, _, _: &Submit, cx| this.submit_find(cx)).detach();
            input
        };
        let tags = TAG_FIELDS
            .into_iter()
            .enumerate()
            .map(|(k, (kind, label, hint))| {
                let input = cx.new(|cx| TextInput::new(hint, cx));
                cx.subscribe(&input, move |this, _, _: &Submit, cx| this.enter_tag(k, cx)).detach();
                cx.subscribe(&input, move |this, _, _: &Changed, cx| this.ask_tags(k, cx)).detach();
                TagField { kind, label, input, picked: vec![], suggestions: vec![], busy: false, failed: None }
            })
            .collect();
        let remembered = |hint: &str, key: &str, cx: &mut Context<Fander>| {
            let saved = lib.setting(key).unwrap_or_default();
            let input = cx.new(|cx| {
                let mut i = TextInput::new(hint, cx);
                i.set_text(saved, cx);
                i
            });
            cx.subscribe(&input, |this, _, _: &Submit, cx| this.submit_find(cx)).detach();
            input
        };
        let hide_authors = remembered("Authors to hide, e.g. name1, name2", HIDE_AUTHORS_SETTING, cx);
        let hide_words = remembered("Words that hide a story, e.g. mpreg, reader", HIDE_WORDS_SETTING, cx);
        let saved = lib.setting(SITES_SETTING).unwrap_or_default();
        let sites: Vec<_> = SearchSite::ALL.into_iter().filter(|s| saved.split(',').any(|n| n == s.name())).collect();
        Self {
            words: field("Search stories, or paste a link to one", Some(icon::SEARCH), cx),
            tags,
            popular: None,
            rating: "",
            complete: false,
            sort: "_score",
            language: "",
            length: "",
            crossover: "",
            hide_authors,
            hide_words,
            more: false,
            sites: if sites.is_empty() { SearchSite::ALL.to_vec() } else { sites },
            query: None,
            round: 0,
            started: Instant::now(),
            results: vec![],
            only: None,
            merged: vec![],
            fixed: 0,
            group: vec![],
            open: None,
            scroll: ScrollHandle::new(),
        }
    }
}

impl FindState {
    /// Puts a site's newly arrived works (`range` of its list) into the mixed list.
    fn place(&mut self, site: SearchSite, range: std::ops::Range<usize>) {
        let start = if self.started.elapsed() < SETTLE {
            // Round-robin, so each site's best matches come first and the sites mix.
            self.group.push((site, range));
            self.merged.truncate(self.fixed);
            self.merged.extend(round_robin(&self.group));
            self.fixed
        } else {
            self.group.clear();
            let start = self.merged.len();
            self.merged.extend(range.map(|i| (site, i)));
            self.fixed = self.merged.len();
            start
        };
        // Sorted by a number: the new answers among themselves (only AO3 sorts on its side).
        let Some(sort) = self.query.as_ref().map(|q| q.sort.clone()) else { return };
        let key = |(s, i): &(SearchSite, usize)| self.results.iter().find(|r| r.site == *s).and_then(|r| r.works.get(*i)?.sort_key(&sort));
        let mut tail: Vec<_> = self.merged[start..].iter().map(|e| (key(e), *e)).collect();
        if tail.iter().any(|(k, _)| k.is_some()) {
            tail.sort_by_key(|(k, _)| std::cmp::Reverse(*k));
            self.merged.splice(start.., tail.into_iter().map(|(_, e)| e));
        }
    }

    /// Before asking for more: what is shown stays put, the next answers mix below it.
    fn settle(&mut self) {
        self.fixed = self.merged.len();
        self.group.clear();
        self.started = Instant::now();
    }
}

/// First of each page, then second of each, and so on.
fn round_robin(group: &[(SearchSite, std::ops::Range<usize>)]) -> Vec<(SearchSite, usize)> {
    let longest = group.iter().map(|(_, r)| r.len()).max().unwrap_or(0);
    (0..longest).flat_map(|i| group.iter().filter(move |(_, r)| i < r.len()).map(move |(s, r)| (*s, r.start + i))).collect()
}

/// A search result as library metadata, for the shared card and details page.
fn meta_of(w: &StoryInfo) -> Meta {
    Meta {
        title: w.title.clone(),
        author: w.author.clone(),
        site: w.site.clone(),
        fandoms: w.fandoms.clone(),
        tags: w.tags.clone(),
        summary: w.summary.clone(),
        rating: w.rating.clone(),
        status: w.status.clone(),
        // "12/?" or "122": the chapters written so far.
        chapters: w.chapters.split('/').next().and_then(|n| n.trim().parse().ok()).unwrap_or(0),
        words: w.words as i64,
    }
}


impl Fander {
    /// Search pressed: starts it and brings the results into view.
    pub(crate) fn submit_find(&mut self, cx: &mut Context<Self>) {
        self.find(cx);
        if self.find.query.is_some() || !matches!(self.download.lookup, crate::pages::download::Lookup::Idle) {
            self.find.scroll.scroll_to_top_of_item(1);
        }
    }

    /// Dev-only (FANDER_DEV_PAGE=search / search-open): a live search, optionally opening the
    /// first result once it is in.
    #[cfg(debug_assertions)]
    pub(crate) fn dev_search(&mut self, open: bool, cx: &mut Context<Self>) {
        self.page = crate::Page::Find;
        self.find.tags[0].picked = vec!["Naruto".into()];
        self.load_popular(cx);
        self.submit_find(cx);
        if open {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(8)).await;
                this.update(cx, |this, cx| {
                    let f = &mut this.find;
                    f.open = f.merged.first().and_then(|(s, i)| f.results.iter().find(|r| r.site == *s)?.works.get(*i).cloned());
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    /// Suggestions for what is typed in tag box `k`: earlier answers at once, AO3's own once the
    /// typing pauses.
    fn ask_tags(&mut self, k: usize, cx: &mut Context<Self>) {
        let fandoms = self.find.tags[0].picked.join(", ");
        let f = &mut self.find.tags[k];
        let (kind, term) = (f.kind, f.input.read(cx).text());
        f.suggestions = source::known_tags(kind, &term, &fandoms);
        f.failed = None;
        f.busy = term.trim().chars().count() >= 2;
        cx.notify();
        if !f.busy {
            return;
        }
        let input = f.input.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TYPING_PAUSE).await;
            // Still typing: the newer keystroke asks instead.
            if cx.read_entity(&input, |i, _| i.text()).ok().as_ref() != Some(&term) {
                return;
            }
            let asked = term.clone();
            let res = cx.background_executor().spawn(async move { source::suggest_tags(kind, &asked, &fandoms) }).await;
            this.update(cx, |this, cx| {
                let f = &mut this.find.tags[k];
                if f.input.read(cx).text() != term {
                    return;
                }
                f.busy = false;
                match res {
                    Ok(names) => f.suggestions = names,
                    Err(e) => f.failed = Some(format!("{e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pick_tag(&mut self, k: usize, name: String, cx: &mut Context<Self>) {
        let f = &mut self.find.tags[k];
        if !f.picked.contains(&name) {
            f.picked.push(name);
        }
        f.input.update(cx, |i, cx| i.set_text("", cx));
        (f.suggestions, f.busy, f.failed) = (vec![], false, None);
        if k == 0 {
            self.load_popular(cx);
        }
        self.redo_find(cx);
    }

    fn unpick_tag(&mut self, k: usize, name: &str, cx: &mut Context<Self>) {
        self.find.tags[k].picked.retain(|n| n != name);
        if k == 0 {
            self.load_popular(cx);
        }
        self.redo_find(cx);
    }

    /// The picked fandoms' most-used relationships, characters and tags, offered under their boxes.
    fn load_popular(&mut self, cx: &mut Context<Self>) {
        let fandoms = self.find.tags[0].picked.join(", ");
        if fandoms.is_empty() {
            self.find.popular = None;
            return;
        }
        if self.find.popular.as_ref().is_some_and(|(f, _)| *f == fandoms) {
            return;
        }
        self.find.popular = Some((fandoms.clone(), None));
        let cookie = self.ao3_cookie();
        cx.spawn(async move |this, cx| {
            let asked = fandoms.clone();
            let res = cx.background_executor().spawn(async move { source::popular_tags(&asked, cookie.as_deref()) }).await;
            this.update(cx, |this, cx| {
                let f = &mut this.find;
                if f.popular.as_ref().is_some_and(|(p, _)| *p == fandoms) {
                    // Nothing to offer if AO3 didn't answer; the boxes still work.
                    f.popular = res.ok().map(|p| (fandoms, Some(p)));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Filters apply straight away once there is a search to redo.
    fn redo_find(&mut self, cx: &mut Context<Self>) {
        if self.find.query.is_some() {
            self.find(cx);
        }
        cx.notify();
    }

    /// Enter in a tag box: picks the suggestion matching what is typed (or the first); with
    /// nothing typed, searches.
    fn enter_tag(&mut self, k: usize, cx: &mut Context<Self>) {
        if self.find.tags[k].input.read(cx).text().trim().is_empty() {
            return self.submit_find(cx);
        }
        if let Err(msg) = self.take_typed(k, true, cx) {
            self.notify_user(&msg, false, cx);
        }
    }

    /// Turns what is typed in tag box `k` into a chip: the suggestion it names (with `first`, the
    /// first one), or the text itself when AO3 can't be asked. Err says what to do instead.
    fn take_typed(&mut self, k: usize, first: bool, cx: &mut Context<Self>) -> Result<(), String> {
        let f = &self.find.tags[k];
        let typed = f.input.read(cx).text().trim().to_string();
        if typed.is_empty() {
            return Ok(());
        }
        let same = f.suggestions.iter().find(|n| n.eq_ignore_ascii_case(&typed)).or(f.suggestions.first().filter(|_| first));
        let name = match (same, &f.failed) {
            (Some(n), _) => n.clone(),
            (None, Some(_)) => typed,
            (None, None) if f.busy => return Err(format!("Waiting for AO3's suggestions for \"{typed}\".")),
            (None, None) => return Err(format!("{}: pick one of the suggestions, or clear \"{typed}\".", f.label)),
        };
        self.pick_tag(k, name, cx);
        Ok(())
    }

    /// Dev-only (FANDER_DEV_PAGE=search-tags): Naruto picked and "kakashi" typed in Relationship,
    /// to see AO3's suggestions.
    #[cfg(debug_assertions)]
    pub(crate) fn dev_tags(&mut self, cx: &mut Context<Self>) {
        self.page = crate::Page::Find;
        self.find.tags[0].picked = vec!["Naruto".into()];
        self.load_popular(cx);
        self.find.tags[1].input.update(cx, |i, cx| i.set_text("kakashi", cx));
        self.ask_tags(1, cx);
    }

    /// Dev-only (FANDER_DEV_PAGE=find-filters): More filters open and scrolled into view.
    #[cfg(debug_assertions)]
    pub(crate) fn dev_filters(&mut self, cx: &mut Context<Self>) {
        self.page = crate::Page::Find;
        self.find.more = true;
        self.find.tags[0].picked = vec!["Naruto".into()];
        self.find.language = "es";
        self.find.scroll.set_offset(point(px(0.), px(-560.)));
        cx.notify();
    }

    /// Starts a new search on every chosen site at once, or looks up a pasted link.
    fn find(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = source::as_link(&self.find.words.read(cx).text()) {
            return self.lookup(url, cx);
        }
        self.download.lookup = crate::pages::download::Lookup::Idle;
        for k in 0..self.find.tags.len() {
            if let Err(msg) = self.take_typed(k, false, cx) {
                return self.notify_user(&msg, false, cx);
            }
        }
        let f = &mut self.find;
        let picked = |k: usize| f.tags[k].picked.join(", ");
        let q = Search {
            words: f.words.read(cx).text(),
            fandom: picked(0),
            relationship: picked(1),
            characters: picked(2),
            tags: picked(3),
            rating: f.rating.into(),
            complete_only: f.complete,
            sort: f.sort.into(),
            exclude: picked(4),
            language: f.language.into(),
            length: f.length.into(),
            crossover: f.crossover.into(),
            hide_authors: f.hide_authors.read(cx).text(),
            hide_words: f.hide_words.read(cx).text(),
        };
        {
            let lib = self.lib.lock().unwrap();
            let _ = lib.set_setting(HIDE_AUTHORS_SETTING, &q.hide_authors);
            let _ = lib.set_setting(HIDE_WORDS_SETTING, &q.hide_words);
        }
        let f = &mut self.find;
        if q.is_empty() {
            return self.notify_user("Type some words or paste a link, or pick a fandom, a relationship or a tag.", false, cx);
        }
        f.query = Some(q);
        f.round += 1;
        f.results.clear();
        f.merged.clear();
        f.settle();
        for site in f.sites.clone() {
            self.find_on(site, cx);
        }
    }

    /// The next page of one site (the first if it has none yet), for the current search.
    fn find_on(&mut self, site: SearchSite, cx: &mut Context<Self>) {
        let f = &mut self.find;
        let Some(q) = f.query.clone() else { return };
        let i = f.results.iter().position(|r| r.site == site).unwrap_or_else(|| {
            f.results.push(SiteResults { site, works: vec![], total: 0, page: 0, has_more: false, loading: false, error: None, hidden: 0 });
            f.results.len() - 1
        });
        let r = &mut f.results[i];
        cx.notify();
        if r.loading {
            return;
        }
        r.loading = true;
        r.error = None;
        let (round, page) = (f.round, r.page + 1);
        let cookie = self.ao3_cookie();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { source::search(site, &q, page, cookie.as_deref()) }).await;
            this.update(cx, |this, cx| {
                let f = &mut this.find;
                let Some(i) = f.results.iter().position(|r| r.site == site).filter(|_| f.round == round) else { return };
                let mut r = f.results.remove(i);
                r.loading = false;
                let start = r.works.len();
                match res {
                    Ok(found) => {
                        r.page = page;
                        r.total = found.total;
                        r.has_more = found.has_more;
                        r.hidden += found.hidden;
                        r.works.extend(found.works);
                    }
                    Err(e) => r.error = Some(format!("{e:#}")),
                }
                let arrived = start..r.works.len();
                let quick = f.started.elapsed() < SETTLE;
                let below = |r: &SiteResults| r.loading || (quick && r.site as usize > site as usize);
                let i = if page > 1 { i } else { f.results.iter().position(below).unwrap_or(f.results.len()) };
                f.results.insert(i, r);
                if !arrived.is_empty() {
                    f.place(site, arrived);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn toggle_site(&mut self, site: SearchSite, cx: &mut Context<Self>) {
        let f = &mut self.find;
        if f.sites == [site] {
            return self.notify_user("Keep at least one website.", false, cx);
        }
        let on = !f.sites.contains(&site);
        f.sites = SearchSite::ALL.into_iter().filter(|s| if *s == site { on } else { f.sites.contains(s) }).collect();
        let names = f.sites.iter().map(|s| s.name()).collect::<Vec<_>>().join(",");
        if !on {
            f.results.retain(|r| r.site != site);
            f.only = f.only.filter(|s| *s != site);
            f.fixed = f.merged[..f.fixed].iter().filter(|(s, _)| *s != site).count();
            f.merged.retain(|(s, _)| *s != site);
            f.group.retain(|(s, _)| *s != site);
        }
        let _ = self.lib.lock().unwrap().set_setting(SITES_SETTING, &names);
        if on {
            self.find_on(site, cx);
        }
        cx.notify();
    }

    pub(crate) fn render_find(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        if let Some(w) = self.find.open.clone() {
            let back = text_button("find-back", Some(icon::BACK), "Find stories", &t).on_click(cx.listener(|this, _, _, cx| {
                this.find.open = None;
                cx.notify();
            }));
            let url = w.url.clone();
            let actions = self.add_button(&w, cx).child(outlined_button("find-web", Some(icon::LINK), "Open in browser", &t).on_click(move |_, _, cx| cx.open_url(&url)));
            return details_view(&meta_of(&w), None, Some(w.url.clone()), back, actions, &t).into_any_element();
        }
        let weak = cx.entity().downgrade();
        let pick = |set: Rc<dyn Fn(&mut FindState)>| -> Handler {
            let weak = weak.clone();
            Rc::new(move |_, cx| {
                weak.update(cx, |this, cx| {
                    set(&mut this.find);
                    this.redo_find(cx);
                })
                .ok();
            })
        };
        let f = &self.find;
        let loading = f.results.iter().any(|r| r.loading);
        let ratings = std::iter::once(("Any", ""))
            .chain(RATINGS.map(|r| (r, r)))
            .map(|(label, id)| (label.into(), f.rating == id, pick(Rc::new(move |f| f.rating = id))))
            .collect();
        let sorts = SORTS.iter().map(|&(label, col)| (label.into(), f.sort == col, pick(Rc::new(move |f| f.sort = col)))).collect();
        let labeled = |label: &'static str, control: AnyElement| div().flex().flex_col().gap_2().child(group_label(label, &t)).child(control);
        let field = |k: usize, cx: &mut Context<Self>| labeled(TAG_FIELDS[k].1, self.tag_field(k, cx).into_any_element()).flex_1().min_w_0();

        let form = card(&t)
            .p_6()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().child(f.words.clone()))
                    .child(outlined_button("find-paste", Some(icon::PASTE), "Paste", &t).h(px(48.)).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            this.find.words.update(cx, |i, cx| i.set_text(text.trim().to_string(), cx));
                            this.submit_find(cx);
                        }
                    })))
                    .child(
                        filled_button("find-go", (!loading).then_some(icon::SEARCH), if loading { "Searching…" } else { "Search" }, &t)
                            .h(px(48.))
                            .w(px(152.))
                            .when(loading, |b| b.pl_4().child(spinner("find-spin", 18., t.on_primary, &t)))
                            .on_click(cx.listener(|this, _, _, cx| this.submit_find(cx))),
                    ),
            )
            .child(labeled(
                "Websites",
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(SearchSite::ALL.into_iter().enumerate().map(|(i, site)| {
                        toggle_chip(("find-site", i), site.name(), f.sites.contains(&site), &t).on_click(cx.listener(move |this, _, _, cx| this.toggle_site(site, cx)))
                    }))
                    .into_any_element(),
            ))
            .when(f.sites.contains(&SearchSite::Ao3) && self.ao3_cookie().is_none(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(13.))
                        .text_color(t.muted)
                        .flex_wrap()
                        .child("Logged out of AO3: it hides some works from guests.")
                        // The same boxes as Settings, so logging in doesn't mean leaving the search.
                        .child(div().w(px(180.)).child(self.settings.ao3_login.clone()))
                        .child(div().w(px(160.)).child(self.settings.ao3_password.clone()))
                        .child(
                            tonal_button("find-ao3-login", None, if self.settings.logging_in { "Logging in…" } else { "Log in" }, &t)
                                .when(!self.settings.logging_in, |b| b.on_click(cx.listener(|this, _, _, cx| this.log_in_ao3(cx)))),
                        ),
                )
            })
            .child(div().flex().items_start().gap_4().child(field(0, cx)).child(field(1, cx)))
            .child(div().flex().items_start().gap_4().child(field(2, cx)).child(field(3, cx)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_5()
                    .child(labeled("Rating", segmented("find-rating", ratings, &t).into_any_element()))
                    .child(
                        labeled("Sort by", segmented("find-sort", sorts, &t).into_any_element()).when(f.sort != "_score" && f.sites.contains(&SearchSite::Wattpad), |d| {
                            d.child(div().text_size(px(13.)).text_color(t.muted).child("Wattpad can't sort, so its results are sorted among those loaded."))
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(px(40.))
                            .text_size(px(14.))
                            .child(switch("find-complete", f.complete, &t).on_click(cx.listener(|this, _, _, cx| {
                                this.find.complete = !this.find.complete;
                                this.redo_find(cx);
                            })))
                            .child("Complete only"),
                    ),
            )
            .child(div().flex().child(
                text_button("find-more-filters", None, if f.more { "Fewer filters" } else { "More filters: leave out, language, length, hide" }, &t)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.find.more = !this.find.more;
                        cx.notify();
                    })),
            ))
            .when(f.more, |d| {
                let choices = |id: &'static str, items: &[(&'static str, &'static str)], on: &'static str, set: fn(&mut FindState, &'static str)| {
                    div().flex().flex_wrap().gap_2().children(items.iter().enumerate().map(|(i, &(label, value))| {
                        let set = pick(Rc::new(move |f| set(f, value)));
                        toggle_chip((id, i), label, on == value, &t).on_click(move |_, w, cx| set(w, cx))
                    }))
                };
                let languages: Vec<(&'static str, &'static str)> = std::iter::once(("Any", "")).chain(LANGUAGES.iter().map(|&(l, c, _)| (l, c))).collect();
                let wattpad = f.sites.contains(&SearchSite::Wattpad);
                d.child(div().flex().items_start().gap_4().child(field(4, cx)).child(div().flex_1().min_w_0()))
                    .child(labeled(
                        "Language",
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(choices("find-lang", &languages, f.language, |f, v| f.language = v))
                            .when(wattpad && f.language.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.muted).child("Wattpad shows English stories unless you pick a language.")))
                            .into_any_element(),
                    ))
                    .child(labeled("Length", choices("find-len", &LENGTHS, f.length, |f, v| f.length = v).into_any_element()))
                    .when(f.sites.contains(&SearchSite::Ao3), |d| {
                        d.child(labeled("Crossovers (AO3 only)", choices("find-cross", &CROSSOVERS, f.crossover, |f, v| f.crossover = v).into_any_element()))
                    })
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_4()
                            .child(labeled("Hide authors", f.hide_authors.clone().into_any_element()).flex_1().min_w_0())
                            .child(labeled("Hide stories with these words", f.hide_words.clone().into_any_element()).flex_1().min_w_0()),
                    )
            });

        // Which site's results to look at; also shows who is still searching.
        let tabs = (f.results.len() > 1).then(|| {
            let all = toggle_chip("find-tab-all", "All", f.only.is_none(), &t).on_click(cx.listener(|this, _, _, cx| {
                this.find.only = None;
                cx.notify();
            }));
            let of = f.results.iter().enumerate().map(|(i, r)| {
                let site = r.site;
                let label = if r.page == 0 { site.name().to_string() } else { format!("{} · {}", site.name(), compact(r.total as i64)) };
                toggle_chip(("find-tab", site as usize), label, f.only == Some(site), &t)
                    .when(r.loading, |c| c.child(spinner(("find-tab-spin", i), 14., t.muted, &t)))
                    .when(r.error.is_some(), |c| c.child(icon(icon::WARNING, 16., t.muted)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.find.only = Some(site);
                        cx.notify();
                    }))
            });
            div().flex().flex_wrap().gap_2().child(all).children(of)
        });
        // A pasted link's preview takes the results' place until it is added or cleared.
        let (tabs, results) = match self.lookup_view(cx) {
            Some(found) => (None, div().child(found)),
            None => (tabs, self.results_list(cx)),
        };

        // Two children, so a search can scroll to the second.
        let column = || div().flex().flex_col().gap_6().w_full().max_w(px(840.));
        let head = div().child(large_title("Find stories", &t)).child(
            div().mt_1().text_size(px(15.)).text_color(t.muted).child("Search AO3 and Wattpad at once, or paste a link from AO3, FanFiction.net, Wattpad, SpaceBattles, Royal Road and more."),
        );
        div()
            .id("find")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&f.scroll)
            .child(div().flex().justify_center().px_10().pt_10().child(column().child(head).child(form)))
            .child(div().flex().justify_center().px_10().pt_6().pb_16().child(column().children(tabs).child(results)))
            .into_any_element()
    }

    /// Picked tags as removable chips, the box, and what AO3 suggests for what is typed.
    fn tag_field(&self, k: usize, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let f = &self.find.tags[k];
        let typed = f.input.read(cx).text();
        let chips = f.picked.iter().enumerate().map(|(i, name)| {
            let name = name.clone();
            div()
                .id(("find-tag-chip", k * 1000 + i))
                .flex()
                .items_center()
                .gap_1()
                .h(px(32.))
                .pl_3()
                .pr_2()
                .rounded(px(8.))
                .bg(t.secondary_container)
                .text_color(t.on_secondary_container)
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .child(name.clone())
                .child(icon(icon::CLOSE, 16., t.on_secondary_container))
                .on_click(cx.listener(move |this, _, _, cx| this.unpick_tag(k, &name, cx)))
        });
        let open = !typed.trim().is_empty() && (f.busy || f.failed.is_some() || !f.suggestions.is_empty() || typed.trim().chars().count() >= 2);
        let hover = alpha(t.text, 0.06);
        let rows = f.suggestions.iter().take(8).enumerate().map(|(i, name)| {
            let name = name.clone();
            div()
                .id(("find-tag-sug", k * 1000 + i))
                .px_4()
                .py_2()
                .text_size(px(14.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(name.clone())
                .on_click(cx.listener(move |this, _, _, cx| this.pick_tag(k, name.clone(), cx)))
        });
        // AO3's list can leave out a real tag even when typed exactly ("Naruto"), so offer the text itself last.
        let exact = typed.trim().to_string();
        let as_typed = (!exact.is_empty() && !f.busy && !f.suggestions.iter().any(|n| n.eq_ignore_ascii_case(&exact))).then(|| {
            div()
                .id(("find-tag-typed", k))
                .px_4()
                .py_2()
                .text_size(px(14.))
                .text_color(t.muted)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(format!("Use \"{exact}\" as typed"))
                .on_click(cx.listener(move |this, _, _, cx| this.pick_tag(k, exact.clone(), cx)))
        });
        let status = if f.busy {
            Some(div().flex().items_center().gap_2().child(spinner(("find-tag-spin", k), 14., t.muted, &t)).child("Asking AO3…").into_any_element())
        } else if let Some(err) = &f.failed {
            Some(
                div()
                    .id(("find-tag-retry", k))
                    .cursor_pointer()
                    .child(format!("{err} Click to try again, or press Enter to use \"{}\" as typed.", typed.trim()))
                    .on_click(cx.listener(move |this, _, _, cx| this.ask_tags(k, cx)))
                    .into_any_element(),
            )
        } else if f.suggestions.is_empty() {
            Some(div().child("AO3 has no tag like that. Try fewer letters or another spelling.").into_any_element())
        } else {
            None
        };
        // Under relationships, characters and tags: what the picked fandoms use most.
        let popular = match (&self.find.popular, k) {
            (Some((fandoms, found)), 1..=3) => Some((fandoms, found)),
            _ => None,
        };
        let popular = popular.map(|(fandoms, found)| {
            let head = div().text_size(px(13.)).text_color(t.muted);
            let Some(found) = found else {
                return div().flex().items_center().gap_2().child(spinner(("find-pop-spin", k), 14., t.muted, &t)).child(head.child("Asking AO3 what is popular…"));
            };
            let list = match k {
                1 => &found.relationships,
                2 => &found.characters,
                _ => &found.freeforms,
            };
            let plain = fandoms.split(", ").next().unwrap_or("").split(" - ").next().unwrap_or("").to_string();
            let chips = list.iter().filter(|(name, _)| !f.picked.contains(name)).take(8).enumerate().map(|(i, (name, n))| {
                let name = name.clone();
                toggle_chip(("find-pop", k * 100 + i), format!("{name} · {}", compact(*n as i64)), false, &t)
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_tag(k, name.clone(), cx)))
            });
            div().flex().flex_col().gap_2().child(head.child(format!("Popular in {plain}"))).child(div().flex().flex_wrap().gap_2().children(chips))
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .when(!f.picked.is_empty(), |d| d.child(div().flex().flex_wrap().gap_2().children(chips)))
            .child(f.input.clone())
            .children(popular.filter(|_| typed.trim().is_empty()))
            .when(open, |d| {
                d.child(
                    card(&t)
                        .py_1()
                        .flex()
                        .flex_col()
                        .border_1()
                        .border_color(t.outline)
                        .children(rows)
                        .children(as_typed)
                        .children(status.map(|s| div().px_4().py_2().text_size(px(13.)).text_color(t.muted).child(s))),
                )
            })
    }

    /// Sites that failed, then the mixed results.
    fn results_list(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let f = &self.find;
        let mine = |s: SearchSite| f.only.is_none_or(|o| o == s);
        let notes = f.results.iter().filter(|r| mine(r.site)).filter_map(|r| {
            let site = r.site;
            let id = site as usize;
            let msg = r.error.clone()?;
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .p_5()
                    .rounded(px(20.))
                    .bg(t.danger_container)
                    .text_color(t.on_danger_container)
                    .child(icon(icon::WARNING, 22., t.on_danger_container))
                    .child(div().flex_1().min_w_0().text_size(px(14.)).child(format!("{}: {msg}", site.name())))
                    .child(tonal_button(("find-retry", id), Some(icon::REFRESH), "Try again", &t).on_click(cx.listener(move |this, _, _, cx| this.find_on(site, cx)))),
            )
        }).collect::<Vec<_>>();
        let shown: Vec<_> = f.merged.iter().filter(|(s, _)| mine(*s)).collect();
        let cards: Vec<_> = shown
            .iter()
            .filter_map(|(s, i)| f.results.iter().find(|r| r.site == *s)?.works.get(*i))
            .map(|w| self.result_card(w, cx).into_any_element())
            .collect();
        let searched = f.results.iter().filter(|r| mine(r.site));
        let loading = searched.clone().any(|r| r.loading);
        let more: Vec<SearchSite> = searched.clone().filter(|r| r.has_more && r.error.is_none()).map(|r| r.site).collect();
        let done = !loading && searched.clone().count() > 0 && searched.clone().all(|r| r.error.is_none());
        let hidden: u64 = searched.clone().map(|r| r.hidden).sum();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(notes)
            .children(cards)
            .when(loading, |d| d.children((0..if shown.is_empty() { 3usize } else { 1 }).map(|i| skeleton(("find-sk", i), relative(1.).into(), 200., 20., &t))))
            // With everything on a page hidden by the user's filters there can still be more to load.
            .when(done && shown.is_empty() && more.is_empty(), |d| d.child(div().text_size(px(14.)).text_color(t.muted).child("No works match. Try fewer filters or other words.")))
            .when(hidden > 0, |d| d.child(div().text_size(px(13.)).text_color(t.muted).child(format!("{hidden} hidden by your filters (left-out tags, length, rating or hidden authors and words)."))))
            .when(!loading && !more.is_empty(), |d| {
                d.child(div().flex().justify_center().child(outlined_button("find-more", None, "Load more", &t).on_click(cx.listener(move |this, _, _, cx| {
                    this.find.settle();
                    for site in more.clone() {
                        this.find_on(site, cx);
                    }
                }))))
            })
    }

    /// Add / Downloading / In library, for a search result.
    fn add_button(&self, w: &StoryInfo, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let busy = self.is_downloading(&w.url);
        let owned = self.books.iter().any(|b| b.source_url.as_deref() == Some(w.url.as_str()));
        let (url, title) = (w.url.clone(), w.title.clone());
        let id = SharedString::from(format!("find-add-{url}"));
        div().flex().flex_wrap().items_center().gap_3().child(
            match (busy, owned) {
                (true, _) => tonal_button(id.clone(), None, "Downloading…", &t).child(spinner(SharedString::from(format!("{id}-spin")), 16., t.on_secondary_container, &t)),
                (false, true) => outlined_button(id.clone(), Some(icon::CHECK), "In library", &t),
                (false, false) => filled_button(id.clone(), Some(icon::DOWNLOAD), "Add", &t),
            }
            .flex_none()
            .when(!busy && !owned, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.start_download(url.clone(), title.clone(), None, cx);
                }))
            }),
        )
    }

    fn result_card(&self, w: &StoryInfo, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let hover = t.outline;
        let open = w.clone();
        story_card(&meta_of(w), None, w.facts(), self.add_button(w, cx).into_any_element(), &t)
            .id(SharedString::from(format!("find-card-{}", w.url)))
            .cursor_pointer()
            .border_2()
            .border_color(gpui::transparent_black())
            .hover(move |s| s.border_color(hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.find.open = Some(open.clone());
                cx.notify();
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn relationships_are_the_leading_run() {
        let tags: Vec<String> = ["A/B", "C & D", "Naruto", "Alpha/Beta/Omega Dynamics"].map(String::from).to_vec();
        let (rels, rest) = crate::pages::library::split_tags(&tags);
        assert_eq!(rels, [&tags[0], &tags[1]]);
        assert_eq!(rest.len(), 2);
    }

    #[::core::prelude::v1::test]
    fn sites_take_turns() {
        let [a, b] = [SearchSite::ALL[0], SearchSite::ALL[1]];
        assert_eq!(round_robin(&[(a, 0..3), (b, 5..6)]), vec![(a, 0), (b, 5), (a, 1), (a, 2)]);
        assert!(round_robin(&[]).is_empty());
    }
}
