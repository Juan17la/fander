//! Find stories: search AO3 and Wattpad at once without leaving the app, or paste a story's link
//! to add it (see download.rs). Results from every site go into one mixed list as they arrive,
//! each card saying where it came from; they are added through the usual background download (Activity).

use crate::assets::icon;
use crate::input::{Changed, Submit, TextInput};
use crate::widgets::*;
use crate::pages::details::details_view;
use crate::pages::library::{badges, day_label, short_site, split_tags};
use crate::pages::lists_page::{Ao3Act, fetch_author_lists, fetch_author_works, fetch_profile, sample};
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
    /// The filters sheet is open.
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
    pub(crate) open: Option<StoryInfo>,
    /// The author page shown (under `open`, if both).
    pub(crate) author: Option<AuthorView>,
    /// A list's page (between `open` and `author`).
    pub(crate) list: Option<crate::pages::lists::ListView>,
    /// Lists mode: AO3 collections matching the words (Wattpad has no list search).
    lists: bool,
    hits: Vec<source::ListSummary>,
    /// The AO3 page Load more goes on from (None: no more); `searched` once a search answered.
    hit_next: Option<u32>,
    searched: bool,
    /// Lists filters: sort, fandom, challenge type, open/closed, one/several fandoms.
    l_sort: &'static str,
    l_challenge: &'static str,
    l_closed: &'static str,
    l_multi: &'static str,
    hit_loading: bool,
    hit_error: Option<String>,
    pub(crate) scroll: ScrollHandle,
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
/// Lists mode's fandom picker: one more tag box after `TAG_FIELDS`, kept out of story searches.
const LIST_FANDOM: usize = TAG_FIELDS.len();
const HIDE_AUTHORS_SETTING: &str = "search_hide_authors";
const HIDE_WORDS_SETTING: &str = "search_hide_words";
/// A bio's first paragraph longer than this (in bytes) starts folded, with Show more.
const BIO_SHORT: usize = 400;
/// Pause in typing before asking AO3.
const TYPING_PAUSE: Duration = Duration::from_millis(350);

/// One writer's works on AO3 or Wattpad, newest first.
pub(crate) struct AuthorView {
    site: SearchSite,
    name: String,
    works: Vec<StoryInfo>,
    total: u64,
    page: u32,
    has_more: bool,
    loading: bool,
    error: Option<String>,
    /// Their series (AO3) or reading lists (Wattpad); None while asked.
    lists: Option<Vec<source::ListSummary>>,
    /// Their AO3 profile; None while asked or if AO3 didn't answer (the works show anyway).
    profile: Option<source::AuthorProfile>,
    bio_open: bool,
}

/// The site an author page can be fetched from, for one name (never "Anonymous").
fn author_site(site: &str, name: &str) -> Option<SearchSite> {
    let name = name.trim();
    (!name.is_empty() && name != "Anonymous").then_some(())?;
    SearchSite::ALL.into_iter().find(|s| s.name() == site)
}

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

/// Turns one active filter off.
type Off = Rc<dyn Fn(&mut Fander, &mut Context<Fander>)>;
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
            .chain([(TagKind::Fandom, "Fandom", "Type to pick, e.g. Naruto")])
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
            // The Filters count and chips follow what is typed.
            cx.subscribe(&input, |_, _, _: &Changed, cx| cx.notify()).detach();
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
            author: None,
            list: None,
            lists: false,
            hits: vec![],
            hit_next: None,
            searched: false,
            l_sort: "works_count",
            l_challenge: "",
            l_closed: "",
            l_multi: "",
            hit_loading: false,
            hit_error: None,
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
        // Sorted by a number: the new answers among themselves (only AO3 sorts on its side, in
        // orders a blurb can't redo, so AO3 alone keeps its own).
        let Some(sort) = self.query.as_ref().map(|q| q.sort.clone()).filter(|_| self.results.len() > 1) else { return };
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
pub(crate) fn meta_of(w: &StoryInfo) -> Meta {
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
        likes: w.likes as i64,
        reads: w.reads as i64,
        cover: w.cover.clone(),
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
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(8)).await;
            this.update(cx, |this, cx| {
                let f = &mut this.find;
                if open {
                    f.open = f.merged.first().and_then(|(s, i)| f.results.iter().find(|r| r.site == *s)?.works.get(*i).cloned());
                } else {
                    f.scroll.scroll_to_top_of_item(1); // the results, for screenshots of the cards
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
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
        self.tags_changed(k, cx);
    }

    fn unpick_tag(&mut self, k: usize, name: &str, cx: &mut Context<Self>) {
        self.find.tags[k].picked.retain(|n| n != name);
        self.tags_changed(k, cx);
    }

    /// After a pick: the fandoms' popular tags, and the search (stories, or lists for its box) again.
    fn tags_changed(&mut self, k: usize, cx: &mut Context<Self>) {
        if k == LIST_FANDOM {
            if self.find.searched {
                self.find_lists(false, cx);
            }
            return cx.notify();
        }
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
            self.notify_user(&msg, Tone::Warn, cx);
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
        // A collection, series, bookmarks or reading list link opens the list.
        if let Some(list) = source::as_link(&self.find.words.read(cx).text()).and_then(|u| source::ListRef::parse(&u)) {
            return self.open_list(list, String::new(), String::new(), cx);
        }
        if self.find.lists {
            return self.find_lists(false, cx);
        }
        if let Some(url) = source::as_link(&self.find.words.read(cx).text()) {
            return self.lookup(url, cx);
        }
        self.download.lookup = crate::pages::download::Lookup::Idle;
        for k in 0..TAG_FIELDS.len() {
            if let Err(msg) = self.take_typed(k, false, cx) {
                return self.notify_user(&msg, Tone::Warn, cx);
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
            complete: if f.complete { "T" } else { "" }.into(),
            sort: f.sort.into(),
            exclude: picked(4),
            language: f.language.into(),
            length: f.length.into(),
            crossover: f.crossover.into(),
            hide_authors: f.hide_authors.read(cx).text(),
            hide_words: f.hide_words.read(cx).text(),
            ..Default::default()
        };
        {
            let lib = self.lib.lock().unwrap();
            let _ = lib.set_setting(HIDE_AUTHORS_SETTING, &q.hide_authors);
            let _ = lib.set_setting(HIDE_WORDS_SETTING, &q.hide_words);
        }
        let f = &mut self.find;
        if q.is_empty() {
            return self.notify_user("Type some words or paste a link, or pick a fandom, a relationship or a tag.", Tone::Warn, cx);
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

    /// Dev-only (FANDER_DEV_PAGE=find-lists): Lists mode searching the typed words.
    #[cfg(debug_assertions)]
    pub(crate) fn dev_lists(&mut self, cx: &mut Context<Self>) {
        self.find.lists = true;
        // FANDER_DEV_LIST_FANDOM=naru: typed in the Fandom box instead of searching.
        if let Ok(typed) = std::env::var("FANDER_DEV_LIST_FANDOM") {
            self.find.tags[LIST_FANDOM].input.update(cx, |i, cx| i.set_text(typed, cx));
            return self.ask_tags(LIST_FANDOM, cx);
        }
        self.find_lists(false, cx);
    }

    /// Lists mode: AO3 collections matching the words and filters; `more` loads the next ones. A
    /// load gathers about 20 (asking AO3 a few pages, a second apart, when empty collections thin
    /// a page out), so it can take a few seconds.
    fn find_lists(&mut self, more: bool, cx: &mut Context<Self>) {
        let f = &mut self.find;
        let q = source::CollectionSearch {
            words: f.words.read(cx).text().trim().to_string(),
            fandom: f.tags[LIST_FANDOM].picked.join(", "),
            sort: f.l_sort.into(),
            challenge: f.l_challenge.into(),
            closed: f.l_closed.into(),
            multifandom: f.l_multi.into(),
        };
        if q.words.is_empty() && q.fandom.is_empty() {
            return self.notify_user("Type part of a collection name or a fandom, or paste a list link.", Tone::Warn, cx);
        }
        if f.hit_loading {
            return;
        }
        if !more {
            f.hits.clear();
            f.hit_next = Some(1);
        }
        let Some(page) = f.hit_next else { return };
        f.hit_loading = true;
        f.hit_error = None;
        let cookie = self.ao3_cookie();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { source::search_collections(&q, page, cookie.as_deref()) }).await;
            this.update(cx, |this, cx| {
                let f = &mut this.find;
                f.hit_loading = false;
                match res {
                    Ok((lists, next)) => {
                        f.hits.extend(lists);
                        f.hit_next = next;
                        f.searched = true;
                    }
                    Err(e) => f.hit_error = Some(format!("{e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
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
            return self.notify_user("Keep at least one website.", Tone::Warn, cx);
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

    /// The story, list or author opened over Find (or over Lists), top one first; None if none is.
    pub(crate) fn render_stack(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.theme;
        if let Some(w) = self.find.open.clone() {
            let back = text_button("find-back", Some(icon::BACK), self.back_label(), &t).on_click(cx.listener(|this, _, _, cx| {
                this.find.open = None;
                cx.notify();
            }));
            let url = w.url.clone();
            let actions = self
                .add_button(&w, cx)
                .children(self.story_ao3_buttons(&w.url, (w.marked_for_later, w.subscribed), cx))
                .child(outlined_button("find-web", Some(icon::LINK), "Open in browser", &t).on_click(move |_, _, cx| cx.open_url(&url)));
            let author = self.author_links(&w.site, &w.author, 15., "find-info-author", cx);
            let comments = self.comments_section(&w.url, meta_of(&w).chapters, cx);
            let source = Some(div().flex().flex_col().gap_6().child(self.source_link(w.url.clone(), cx)).children(comments).into_any_element());
            return Some(details_view(&meta_of(&w), None, source, back, actions, author, &self.scroll("details"), &t).into_any_element());
        }
        if self.find.list.is_some() {
            return Some(self.render_list(cx));
        }
        if self.find.author.is_some() {
            return Some(self.render_author(cx));
        }
        None
    }

    /// Back from a story or author goes to the page under it: Find, or Lists.
    fn back_label(&self) -> &'static str {
        if self.page == crate::Page::Lists { "Back" } else { "Find stories" }
    }

    /// Find in its Lists mode, from the Lists page's "Search AO3 collections".
    pub(crate) fn open_find_lists(&mut self, cx: &mut Context<Self>) {
        self.go(crate::Page::Find, cx);
        (self.find.open, self.find.list, self.find.author) = (None, None, None);
        self.find.lists = true;
    }

    pub(crate) fn render_find(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        if let Some(stacked) = self.render_stack(cx) {
            return stacked;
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
        let labeled = |label: &'static str, control: AnyElement| div().flex().flex_col().gap_2().child(group_label(label, &t)).child(control);
        let field = |k: usize, cx: &mut Context<Self>| labeled(TAG_FIELDS[k].1, self.tag_field(k, cx).into_any_element()).flex_1().min_w_0();

        let active = self.active_filters(cx);
        let count = active.len();
        let filters_chip = div()
            .id("find-filters")
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(36.))
            .px_4()
            .rounded_full()
            .text_size(px(13.))
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            // The tertiary tone sets it apart from the site chips beside it.
            .bg(t.tertiary_container)
            .text_color(t.on_tertiary_container)
            .hover(move |s| s.bg(crate::theme::mix(t.tertiary_container, t.on_tertiary_container, 0.08)))
            .child(icon(icon::FILTER, 16., t.on_tertiary_container))
            .child(if count > 0 { format!("Filters · {count}") } else { "Filters".to_string() })
            .on_click(cx.listener(|this, _, _, cx| {
                this.find.more = !this.find.more;
                cx.notify();
            }));
        // Built before `chips`, which holds on to `cx` until the page is put together.
        let list_fandom = self.tag_field(LIST_FANDOM, cx);
        // What is on, each removable without opening the sheet.
        let chips = active.into_iter().enumerate().map(|(i, (label, off))| {
            div()
                .id(("find-on", i))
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
                .child(div().max_w(px(320.)).truncate().child(label))
                .child(icon(icon::CLOSE, 16., t.on_secondary_container))
                .on_click(cx.listener(move |this, _, _, cx| off(this, cx)))
        });

        let lists_mode = f.lists;
        let mode = |lists: bool| -> Handler {
            let weak = weak.clone();
            Rc::new(move |_, cx| {
                weak.update(cx, |this, cx| {
                    this.find.lists = lists;
                    cx.notify();
                })
                .ok();
            })
        };
        let searching = if lists_mode { f.hit_loading } else { loading };
        let form = card(&t)
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().flex().child(segmented("find-mode", vec![("Stories".into(), !lists_mode, mode(false)), ("Lists".into(), lists_mode, mode(true))], &t)))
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
                        filled_button("find-go", (!searching).then_some(icon::SEARCH), if searching { "Searching…" } else { "Search" }, &t)
                            .h(px(48.))
                            .w(px(152.))
                            .when(searching, |b| b.pl_4().child(spinner("find-spin", 18., t.on_primary, &t)))
                            .on_click(cx.listener(|this, _, _, cx| this.submit_find(cx))),
                    ),
            )
            .when(lists_mode, |d| {
                let lpick = |set: fn(&mut FindState, &'static str), v: &'static str| {
                    let weak = weak.clone();
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        weak.update(cx, |this, cx| {
                            set(&mut this.find, v);
                            if this.find.searched {
                                this.find_lists(false, cx);
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                };
                let chips = |id: &'static str, items: &[(&'static str, &'static str)], on: &'static str, set: fn(&mut FindState, &'static str)| {
                    // One line, no wrap: a wrapping row inside a labelled column is measured as if every
                    // chip wrapped, leaving a tall empty gap above the results. These rows fit the page.
                    div().flex().gap_2().children(items.iter().enumerate().map(|(i, &(label, value))| toggle_chip((id, i), label, on == value, &t).on_click(lpick(set, value))))
                };
                let labeled = |label: &'static str, control: AnyElement| div().flex().flex_col().gap_2().child(group_label(label, &t)).child(control);
                d.child(labeled("Sort by", chips("lst-sort", &source::COLLECTION_SORTS, f.l_sort, |f, v| f.l_sort = v).into_any_element()))
                    .child(labeled("Fandom", list_fandom.into_any_element()))
                    .child(labeled("Type", chips("lst-type", &source::CHALLENGES, f.l_challenge, |f, v| f.l_challenge = v).into_any_element()))
                    .child(labeled("Taking new works", chips("lst-open", &[("Any", ""), ("Open", "false"), ("Closed", "true")], f.l_closed, |f, v| f.l_closed = v).into_any_element()))
                    .child(labeled("Fandoms", chips("lst-multi", &[("Any", ""), ("One fandom", "false"), ("Several", "true")], f.l_multi, |f, v| f.l_multi = v).into_any_element()))
                    .child(div().text_size(px(13.)).text_color(t.muted).child(
                    "Finds AO3 collections. For a series, bookmarks or a Wattpad reading list, paste its link.",
                ))
            })
            // Filters first, then the websites, on one line: the whole search at a glance.
            .when(!lists_mode, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(filters_chip)
                        .children(SearchSite::ALL.into_iter().enumerate().map(|(i, site)| {
                            toggle_chip(("find-site", i), short_site(site.name()), f.sites.contains(&site), &t).on_click(cx.listener(move |this, _, _, cx| this.toggle_site(site, cx)))
                        })),
                )
                .when(count > 0, |d| d.child(div().flex().flex_wrap().gap_2().children(chips)))
            })
            .when(f.sites.contains(&SearchSite::Ao3) && self.ao3_cookie().is_none(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(13.))
                        .text_color(t.muted)
                        .child("Logged out of AO3: it hides some works from guests.")
                        .child(text_button("find-ao3-login", None, "Log in", &t).on_click(cx.listener(|this, _, _, cx| this.open_ao3(cx)))),
                )
            });

        // All the filters, grouped, in a sheet that ends in Search. Same controls as before; they
        // still apply at once when there is a search to redo.
        let sheet = f.more.then(|| {
            let sheet_scroll = self.scroll("find-sheet");
            let choices = |id: &'static str, items: &[(&'static str, &'static str)], on: &'static str, set: fn(&mut FindState, &'static str)| {
                div().flex().flex_wrap().gap_2().children(items.iter().enumerate().map(|(i, &(label, value))| {
                    let set = pick(Rc::new(move |f| set(f, value)));
                    toggle_chip((id, i), label, on == value, &t).on_click(move |_, w, cx| set(w, cx))
                }))
            };
            let languages: Vec<(&'static str, &'static str)> = std::iter::once(("Any", "")).chain(LANGUAGES.iter().map(|&(l, c, _)| (l, c))).collect();
            let wattpad = f.sites.contains(&SearchSite::Wattpad);
            let note = |text: &'static str| div().text_size(px(13.)).text_color(t.muted).child(text);
            let group = |title: &'static str| div().pt_2().text_size(px(18.)).font_weight(FontWeight::BOLD).child(title);
            let body = div()
                .flex()
                .flex_col()
                .gap_5()
                .px_6()
                .pb_6()
                .child(group("What to find"))
                .child(field(0, cx))
                .child(field(1, cx))
                .child(field(2, cx))
                .child(field(3, cx))
                .child(group("Narrow down"))
                .child(labeled("Rating", segmented("find-rating", ratings, &t).into_any_element()))
                .child(labeled("Sort by", choices("find-sort", &SORTS, f.sort, |f, v| f.sort = v).into_any_element()).when(f.sort != "_score" && wattpad, |d| {
                    d.child(note("Wattpad can't sort, so its results are sorted among those loaded."))
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(14.))
                        .child(switch("find-complete", f.complete, &t).on_click(cx.listener(|this, _, _, cx| {
                            this.find.complete = !this.find.complete;
                            this.redo_find(cx);
                        })))
                        .child("Complete only"),
                )
                .child(labeled(
                    "Language",
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(choices("find-lang", &languages, f.language, |f, v| f.language = v))
                        .when(wattpad && f.language.is_empty(), |d| d.child(note("Wattpad shows English stories unless you pick a language.")))
                        .into_any_element(),
                ))
                .child(labeled("Length", choices("find-len", &LENGTHS, f.length, |f, v| f.length = v).into_any_element()))
                .when(f.sites.contains(&SearchSite::Ao3), |d| d.child(labeled("Crossovers (AO3 only)", choices("find-cross", &CROSSOVERS, f.crossover, |f, v| f.crossover = v).into_any_element())))
                .child(group("Hide"))
                .child(labeled("Leave out these tags", self.tag_field(4, cx).into_any_element()))
                .child(labeled("Hide authors", f.hide_authors.clone().into_any_element()))
                .child(labeled("Hide stories with these words", f.hide_words.clone().into_any_element()));
            let slide = if t.reduce_motion { 0. } else { 48. };
            div()
                .id("find-sheet")
                .absolute()
                .top(px(8.))
                .right(px(8.))
                .bottom(px(8.))
                .w(px(460.))
                .flex()
                .flex_col()
                .rounded(px(28.))
                .bg(t.surface_hi)
                .shadow_lg()
                .occlude()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_between()
                        .h(px(64.))
                        .pl_6()
                        .pr_3()
                        .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child("Filters"))
                        .child(icon_button("find-sheet-x", icon::CLOSE, &t).on_click(cx.listener(|this, _, _, cx| {
                            this.find.more = false;
                            cx.notify();
                        }))),
                )
                .child(div().id("find-sheet-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&sheet_scroll).child(body).child(scrollbar(&sheet_scroll, &t)))
                .child(
                    div().flex_none().p_4().child(
                        filled_button("find-sheet-go", Some(icon::SEARCH), "Search", &t).h(px(48.)).justify_center().on_click(cx.listener(|this, _, _, cx| {
                            this.find.more = false;
                            this.submit_find(cx);
                        })),
                    ),
                )
                .with_animation("find-sheet-in", Animation::new(Duration::from_millis(300)).with_easing(ease_out), move |d, p| d.opacity(p).right(px(8. - slide * (1. - p))))
        });

        // Which site's results to look at; also shows who is still searching.
        let tabs = (f.results.len() > 1).then(|| {
            let all = toggle_chip("find-tab-all", "All", f.only.is_none(), &t).on_click(cx.listener(|this, _, _, cx| {
                this.find.only = None;
                cx.notify();
            }));
            let of = f.results.iter().enumerate().map(|(i, r)| {
                let site = r.site;
                let label = if r.page == 0 { short_site(site.name()).to_string() } else { format!("{} · {}", short_site(site.name()), compact(r.total as i64)) };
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
            _ if lists_mode => (None, self.hits_list(cx)),
            Some(found) => (None, div().child(found)),
            None => (tabs, self.results_list(cx)),
        };

        // Two children, so a search can scroll to the second.
        let column = || div().flex().flex_col().gap_6().w_full().max_w(px(840.));
        let head = div().child(large_title("Find stories", &t)).child(
            div().mt_1().text_size(px(15.)).text_color(t.muted).child("Search AO3 and Wattpad, or paste a link to any story."),
        );
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("find")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&f.scroll)
                    .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
                    .child(page(column().child(head).child(form).children(tabs).child(results)))
                    .child(scrollbar(&f.scroll, &t)),
            )
            .children(back_to_top("find-top", &f.scroll, &t))
            .children(sheet)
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

    /// Lists mode's results: collections as cards, then Load more.
    fn hits_list(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let f = &self.find;
        let cards: Vec<AnyElement> = f.hits.iter().enumerate().map(|(i, l)| self.list_card(l, ("find-hit", i), cx).into_any_element()).collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(cards)
            .when_some(f.hit_error.clone(), |d, e| d.child(div().text_size(px(14.)).text_color(t.on_danger_container).child(e)))
            .when(f.hit_loading, |d| d.child(skeleton("find-hit-sk", relative(1.).into(), 80., 20., &t)))
            .when(!f.hit_loading && f.searched && f.hits.is_empty() && f.hit_error.is_none(), |d| {
                d.child(div().text_size(px(14.)).text_color(t.muted).child("No AO3 collections with works match. Try fewer or other words."))
            })
            .when(!f.hit_loading && f.searched && f.hit_next.is_some(), |d| {
                d.child(div().flex().justify_center().child(outlined_button("find-hit-more", None, "Load more", &t).on_click(cx.listener(|this, _, _, cx| this.find_lists(true, cx)))))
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

    /// Every filter that is on, as (chip text, how to turn it off): shown under the Filters chip.
    fn active_filters(&self, cx: &App) -> Vec<(String, Off)> {
        let f = &self.find;
        let named = |items: &[(&'static str, &'static str)], v: &str| items.iter().find(|i| i.1 == v).map_or(v.to_string(), |i| i.0.to_string());
        let set = |change: fn(&mut FindState)| -> Off {
            Rc::new(move |this: &mut Fander, cx: &mut Context<Fander>| {
                change(&mut this.find);
                this.redo_find(cx);
            })
        };
        let mut out: Vec<(String, Off)> = vec![];
        for (k, field) in f.tags.iter().enumerate().take(TAG_FIELDS.len()) {
            for name in &field.picked {
                let n = name.clone();
                out.push((if k == 4 { format!("Without {name}") } else { name.clone() }, Rc::new(move |this, cx| this.unpick_tag(k, &n, cx))));
            }
        }
        if !f.rating.is_empty() {
            out.push((f.rating.to_string(), set(|f| f.rating = "")));
        }
        if f.sort != "_score" {
            out.push((format!("Sort: {}", named(&SORTS, f.sort)), set(|f| f.sort = "_score")));
        }
        if f.complete {
            out.push(("Complete only".into(), set(|f| f.complete = false)));
        }
        if !f.language.is_empty() {
            let languages: Vec<(&'static str, &'static str)> = LANGUAGES.iter().map(|&(l, c, _)| (l, c)).collect();
            out.push((named(&languages, f.language), set(|f| f.language = "")));
        }
        if !f.length.is_empty() {
            out.push((named(&LENGTHS, f.length), set(|f| f.length = "")));
        }
        if !f.crossover.is_empty() {
            out.push((format!("Crossovers: {}", named(&CROSSOVERS, f.crossover).to_lowercase()), set(|f| f.crossover = "")));
        }
        for (label, input, key) in [("Hiding authors", &f.hide_authors, HIDE_AUTHORS_SETTING), ("Hiding words", &f.hide_words, HIDE_WORDS_SETTING)] {
            let text = input.read(cx).text();
            if !text.trim().is_empty() {
                let input = input.clone();
                out.push((
                    format!("{label}: {}", text.trim()),
                    Rc::new(move |this, cx| {
                        input.update(cx, |i, cx| i.set_text("", cx));
                        let _ = this.lib.lock().unwrap().set_setting(key, "");
                        this.redo_find(cx);
                    }),
                ));
            }
        }
        out
    }

    /// A search result (FanFiction-app density, Fander's cover and serif): cover beside title,
    /// author, fandom and badges; tags in one row that scrolls sideways; summary; then the numbers
    /// readers judge by.
    pub(crate) fn result_card(&self, w: &StoryInfo, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let hover = t.outline;
        let open = w.clone();
        let m = meta_of(w);
        let (rels, tags) = split_tags(&w.tags);
        let wattpad = w.site == "Wattpad";
        let stat = |ic: &'static str, value: String| {
            div().flex().items_center().gap_1p5().child(icon(ic, 16., t.muted)).child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(value))
        };
        let plain_author = div().text_size(px(14.)).text_color(t.muted).truncate().child(if w.author.is_empty() { "Unknown author".to_string() } else { format!("by {}", w.author) });
        let author = self.author_links(&w.site, &w.author, 14., "find-card-author", cx).unwrap_or_else(|| plain_author.into_any_element());
        card(&t)
            .id(SharedString::from(format!("find-card-{}", w.url)))
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .cursor_pointer()
            .border_2()
            .border_color(gpui::transparent_black())
            .hover(move |s| s.border_color(hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.find.open = Some(open.clone());
                cx.notify();
            }))
            .child(
                div().flex().gap_5().child(cover(&m, 96., None, &t)).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap_3()
                                .child(div().flex_1().min_w_0().font_family("PT Serif").text_size(px(20.)).font_weight(FontWeight::BOLD).line_height(relative(1.2)).line_clamp(2).child(w.title.clone()))
                                .child(self.add_button(w, cx)),
                        )
                        .child(author)
                        .when(!w.fandoms.is_empty(), |d| d.child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).line_clamp(2).child(w.fandoms.join(", "))))
                        .child(div().flex().flex_wrap().gap_2().mt_2().children(badges(&m, &t))),
                ),
            )
            // The first relationships on their own row, romance ("A/B") and friendship ("A & B") in different tones.
            .when(!rels.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .min_w_0()
                        .children(rels.iter().take(2).map(|r| {
                            let (bg, on) = if r.contains('/') { (t.primary_container, t.on_primary_container) } else { (t.secondary_container, t.on_secondary_container) };
                            badge((*r).clone(), bg, on).flex_shrink().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis()
                        }))
                        .when(rels.len() > 2, |d| d.child(div().flex_none().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(format!("+{}", rels.len() - 2)))),
                )
            })
            // One row that scrolls sideways, so a 60-tag story is no taller than a 3-tag one.
            .when(!tags.is_empty(), |d| {
                d.child(
                    div()
                        .id(SharedString::from(format!("find-tags-{}", w.url)))
                        .flex()
                        .gap_1p5()
                        .overflow_x_scroll()
                        .children(tags.iter().map(|tag| chip((*tag).clone(), &t))),
                )
            })
            .when(!w.summary.trim().is_empty(), |d| d.child(div().text_size(px(14.)).line_height(relative(1.5)).text_color(t.muted).line_clamp(3).child(w.summary.replace("\n\n", " "))))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_5()
                    .gap_y_2()
                    .child(stat(icon::LINES, format!("{} words", compact(w.words as i64))))
                    .child(stat(icon::BOOK, format!("{} {}", w.chapters, if w.chapters == "1" { "chapter" } else { "chapters" })))
                    .when(w.likes > 0, |d| d.child(stat(icon::HEART, format!("{} {}", compact(w.likes as i64), if wattpad { "votes" } else { "kudos" }))))
                    .when(w.reads > 0, |d| d.child(stat(icon::EYE, format!("{} {}", compact(w.reads as i64), if wattpad { "reads" } else { "hits" }))))
                    .when(!w.updated.is_empty(), |d| d.child(stat(icon::REFRESH, format!("Updated {}", day_label(&w.updated))))),
            )
    }

    /// "by A, B" with every name that has an author page as a link to it; None when none has one.
    pub(crate) fn author_links(&self, site: &str, authors: &str, size: f32, id: &'static str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.theme;
        let names: Vec<String> = authors.split(", ").map(str::to_string).collect();
        if !names.iter().any(|n| author_site(site, n).is_some()) {
            return None;
        }
        let hover = alpha(t.primary, 0.12);
        let mut row = div().flex().flex_wrap().items_center().text_size(px(size)).text_color(t.muted).child("by\u{a0}");
        for (i, name) in names.into_iter().enumerate() {
            if i > 0 {
                row = row.child(",\u{a0}");
            }
            row = match author_site(site, &name) {
                Some(s) => row.child(
                    div()
                        .id((id, i))
                        .rounded(px(6.))
                        .text_color(t.primary)
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .hover(move |st| st.bg(hover))
                        .child(name.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.open_author(s, name.clone(), cx);
                        })),
                ),
                None => row.child(name),
            };
        }
        Some(row.into_any_element())
    }

    /// Shows one writer's works (from any page), newest first.
    pub(crate) fn open_author(&mut self, site: SearchSite, name: String, cx: &mut Context<Self>) {
        self.go(self.stack_page(), cx);
        self.find.open = None;
        self.find.list = None;
        self.find.author = Some(AuthorView { site, name: name.clone(), works: vec![], total: 0, page: 0, has_more: false, loading: false, error: None, lists: None, profile: None, bio_open: false });
        self.find.scroll.set_offset(point(px(0.), px(0.)));
        self.load_author(cx);
        let cookie = self.ao3_cookie();
        // The profile (bio, Subscribe) comes in beside the works and never holds them up.
        if site == SearchSite::Ao3 {
            let (asked, name, cookie) = (name.clone(), name.clone(), cookie.clone());
            cx.spawn(async move |this, cx| {
                let res = cx.background_executor().spawn(async move { fetch_profile(&asked, cookie.as_deref()) }).await;
                this.update(cx, |this, cx| {
                    if let Some(a) = this.find.author.as_mut().filter(|a| a.site == site && a.name == name) {
                        a.profile = res.ok();
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        cx.spawn(async move |this, cx| {
            let asked = name.clone();
            let res = cx.background_executor().spawn(async move { fetch_author_lists(site, &asked, cookie.as_deref()) }).await;
            this.update(cx, |this, cx| {
                if let Some(a) = this.find.author.as_mut().filter(|a| a.site == site && a.name == name) {
                    a.lists = Some(res.unwrap_or_default()); // nothing to show if the site didn't answer; the works still do
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The author page's next page of works.
    fn load_author(&mut self, cx: &mut Context<Self>) {
        let Some(a) = self.find.author.as_mut() else { return };
        if a.loading {
            return;
        }
        a.loading = true;
        a.error = None;
        let (site, name, page) = (a.site, a.name.clone(), a.page + 1);
        let cookie = self.ao3_cookie();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let asked = name.clone();
            let res = cx.background_executor().spawn(async move { fetch_author_works(site, &asked, page, cookie.as_deref()) }).await;
            this.update(cx, |this, cx| {
                // Gone back, or on to another author: drop the answer.
                let Some(a) = this.find.author.as_mut().filter(|a| a.site == site && a.name == name) else { return };
                a.loading = false;
                match res {
                    Ok(found) => {
                        a.page = page;
                        a.total = found.total;
                        a.has_more = found.has_more;
                        a.works.extend(found.works);
                    }
                    Err(e) => a.error = Some(format!("{e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn render_author(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let back = text_button("author-back", Some(icon::BACK), self.back_label(), &t).on_click(cx.listener(|this, _, _, cx| {
            this.find.author = None;
            cx.notify();
        }));
        let a = self.find.author.as_ref().unwrap();
        let wattpad = a.site == SearchSite::Wattpad;
        let noun = match (wattpad, a.total == 1) {
            (true, true) => "story",
            (true, false) => "stories",
            (false, true) => "work",
            (false, false) => "works",
        };
        let (light, deep) = crate::theme::cover_colors(&a.name);
        let initial = a.name.chars().next().unwrap_or('?').to_uppercase().to_string();
        let subtitle = if a.page == 0 { short_site(a.site.name()).to_string() } else { format!("{} · {} {noun}", short_site(a.site.name()), compact(a.total as i64)) };
        let head = div()
            .flex()
            .items_center()
            .gap_5()
            .child(div().size(px(72.)).flex_none().rounded_full().flex().items_center().justify_center().bg(light).text_color(deep).text_size(px(30.)).font_weight(FontWeight::BOLD).child(initial))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .min_w_0()
                    .child(div().text_size(px(30.)).font_weight(FontWeight::BOLD).line_height(relative(1.15)).child(a.name.clone()))
                    .child(div().text_size(px(15.)).text_color(t.muted).child(subtitle)),
            );
        let logged_out = !wattpad && self.ao3_cookie().is_none() && !sample();
        // AO3 authors: their bio (short until Show more), public bookmarks and Subscribe.
        // Only once the profile answered; a failed one leaves just the works.
        let ao3 = a.profile.as_ref().filter(|_| !wattpad).map(|p| {
            let name = a.name.clone();
            let paragraphs: Vec<String> = p.bio.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect();
            // Folded: the first paragraph, at most four lines.
            let long = paragraphs.len() > 1 || paragraphs.first().is_some_and(|p| p.len() > BIO_SHORT);
            let bio_open = a.bio_open;
            // Logged in, AO3 shows no Subscribe on the user's own profile.
            let subscribe = ((self.ao3_cookie().is_none() && !sample()) || p.subscribed.is_some()).then(|| self.ao3_button(Ao3Act::Subscribe, &source::ListRef::Author(name.clone()).url(), p.subscribed, cx));
            div()
                .flex()
                .flex_col()
                .gap_3()
                .when(!paragraphs.is_empty(), |d| {
                    let shown = if bio_open { paragraphs.len() } else { 1 };
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap_2()
                            .children(paragraphs.into_iter().take(shown).map(|p| {
                                div().w_full().text_size(px(15.)).line_height(relative(1.5)).when(!bio_open, |d| d.line_clamp(4)).child(p)
                            }))
                            .when(long, |d| {
                                d.child(text_button("author-bio-more", None, if bio_open { "Show less" } else { "Show more" }, &t).ml(px(-12.)).on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(a) = this.find.author.as_mut() {
                                        a.bio_open = !a.bio_open;
                                    }
                                    cx.notify();
                                })))
                            }),
                    )
                })
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .child(outlined_button("author-bookmarks", Some(icon::BOOKMARK), "Bookmarks", &t).on_click(cx.listener(move |this, _, _, cx| {
                            this.open_list(source::ListRef::Bookmarks(name.clone()), String::new(), String::new(), cx)
                        })))
                        .children(subscribe),
                )
        });
        let a = self.find.author.as_ref().unwrap();
        let (error, loading, empty, more) = (a.error.clone(), a.loading, a.works.is_empty(), a.has_more);
        let works = a.works.clone();
        let lists = a.lists.clone().unwrap_or_default();
        let cards: Vec<AnyElement> = works.iter().map(|w| self.result_card(w, cx).into_any_element()).collect();
        let list_cards: Vec<AnyElement> = lists.iter().enumerate().map(|(i, l)| self.list_card(l, ("author-list", i), cx).into_any_element()).collect();
        div()
            .id("author")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.find.scroll)
            .child(
                page(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .w_full()
                        .max_w(px(840.))
                        .child(div().flex().ml(px(-12.)).child(back))
                        .child(head)
                        .children(ao3)
                        .when(logged_out, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(px(13.))
                                    .text_color(t.muted)
                                    .child("Logged out of AO3: it hides some works from guests.")
                                    .child(text_button("author-login", None, "Log in", &t).on_click(cx.listener(|this, _, _, cx| this.open_ao3(cx)))),
                            )
                        })
                        .when(!list_cards.is_empty(), |d| {
                            d.child(section_heading(if wattpad { "Reading lists" } else { "Series" }, &t))
                                .children(list_cards)
                                .child(section_heading(if wattpad { "Stories" } else { "Works" }, &t))
                        })
                        // Cards in a column of their own: as direct children of this one, each gets measured
                        // with its stats row wrapped one per line and ends up ~150px too tall.
                        .child(div().flex().flex_col().gap_4().children(cards))
                        .when_some(error, |d, msg| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_4()
                                    .p_5()
                                    .rounded(px(20.))
                                    .bg(t.danger_container)
                                    .text_color(t.on_danger_container)
                                    .child(icon(icon::WARNING, 22., t.on_danger_container))
                                    .child(div().flex_1().min_w_0().text_size(px(14.)).child(msg))
                                    .child(tonal_button("author-retry", Some(icon::REFRESH), "Try again", &t).on_click(cx.listener(|this, _, _, cx| this.load_author(cx)))),
                            )
                        })
                        .when(loading, |d| d.children((0..if empty { 3usize } else { 1 }).map(|i| skeleton(("author-sk", i), relative(1.).into(), 200., 20., &t))))
                        .when(!loading && empty && self.find.author.as_ref().is_some_and(|a| a.error.is_none() && a.page > 0), |d| {
                            d.child(div().text_size(px(14.)).text_color(t.muted).child(if wattpad { "No stories to show." } else { "No works to show." }))
                        })
                        .when(!loading && more, |d| {
                            d.child(div().flex().justify_center().child(outlined_button("author-more", None, "Load more", &t).on_click(cx.listener(|this, _, _, cx| this.load_author(cx)))))
                        }),
                ),
            )
            .child(scrollbar(&self.find.scroll, &t))
            .into_any_element()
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
    fn card_labels() {
        use crate::pages::library::{short_rating, short_site};
        assert_eq!((short_site("Archive of Our Own"), short_site("Wattpad")), ("AO3", "Wattpad"));
        assert_eq!((short_rating("Teen And Up Audiences"), short_rating("Explicit")), ("Teen", "Explicit"));
        assert_eq!((day_label("2016-03-16"), day_label("2024-12-01"), day_label("sometime")), ("16 Mar 2016".to_string(), "1 Dec 2024".to_string(), "sometime".to_string()));
        assert_eq!(author_site("Archive of Our Own", "Stand_of_Fish"), Some(SearchSite::Ao3));
        assert_eq!(author_site("Archive of Our Own", "Anonymous"), None);
        assert_eq!(author_site("fanfiction.net", "someone"), None);
    }

    #[::core::prelude::v1::test]
    fn sites_take_turns() {
        let [a, b] = [SearchSite::ALL[0], SearchSite::ALL[1]];
        assert_eq!(round_robin(&[(a, 0..3), (b, 5..6)]), vec![(a, 0), (b, 5), (a, 1), (a, 2)]);
        assert!(round_robin(&[]).is_empty());
    }
}
