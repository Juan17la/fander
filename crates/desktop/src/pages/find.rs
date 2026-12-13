//! Find stories: search several fanfiction sites at once without leaving the app. Results from
//! every site go into one mixed list as they arrive, each card saying where it came from; they
//! are added through the usual background download (Activity).

use crate::assets::icon;
use crate::input::{Submit, TextInput};
use crate::widgets::*;
use crate::pages::details::details_view;
use crate::pages::library::story_card;
use crate::Fander;
use fander_core::library::{Library, Meta};
use fander_core::source::{self, RATINGS, Search, SearchSite, StoryInfo};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct FindState {
    words: Entity<TextInput>,
    fandom: Entity<TextInput>,
    relationship: Entity<TextInput>,
    characters: Entity<TextInput>,
    tags: Entity<TextInput>,
    rating: &'static str,
    complete: bool,
    sort: &'static str,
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

struct SiteResults {
    site: SearchSite,
    works: Vec<StoryInfo>,
    total: u64,
    page: u32,
    has_more: bool,
    loading: bool,
    error: Option<String>,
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
        let saved = lib.setting(SITES_SETTING).unwrap_or_default();
        let sites: Vec<_> = SearchSite::ALL.into_iter().filter(|s| saved.split(',').any(|n| n == s.name())).collect();
        Self {
            words: field("Words to look for, e.g. time travel", Some(icon::SEARCH), cx),
            fandom: field("e.g. Naruto", None, cx),
            relationship: field("e.g. Hatake Kakashi/Umino Iruka", None, cx),
            characters: field("e.g. Hatake Kakashi, Tenten", None, cx),
            tags: field("e.g. Fluff, Slow Burn", None, cx),
            rating: "",
            complete: false,
            sort: "_score",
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
        if self.started.elapsed() < SETTLE {
            // Round-robin, so each site's best matches come first and the sites mix.
            self.group.push((site, range));
            self.merged.truncate(self.fixed);
            self.merged.extend(round_robin(&self.group));
        } else {
            self.group.clear();
            self.merged.extend(range.map(|i| (site, i)));
            self.fixed = self.merged.len();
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

const SORTS: [(&str, &str); 4] = [("Best match", "_score"), ("Kudos", "kudos_count"), ("Updated", "revised_at"), ("Words", "word_count")];

impl Fander {
    /// Search pressed: starts it and brings the results into view.
    fn submit_find(&mut self, cx: &mut Context<Self>) {
        self.find(cx);
        if self.find.query.is_some() {
            self.find.scroll.scroll_to_top_of_item(1);
        }
    }

    /// Dev-only (FANDER_DEV_PAGE=search / search-open): a live search, optionally opening the
    /// first result once it is in.
    #[cfg(debug_assertions)]
    pub(crate) fn dev_search(&mut self, open: bool, cx: &mut Context<Self>) {
        self.page = crate::Page::Find;
        self.find.fandom.update(cx, |i, cx| i.set_text("Naruto", cx));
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

    /// Starts a new search on every chosen site at once.
    fn find(&mut self, cx: &mut Context<Self>) {
        let f = &mut self.find;
        let q = Search {
            words: f.words.read(cx).text(),
            fandom: f.fandom.read(cx).text(),
            relationship: f.relationship.read(cx).text(),
            characters: f.characters.read(cx).text(),
            tags: f.tags.read(cx).text(),
            rating: f.rating.into(),
            complete_only: f.complete,
            sort: f.sort.into(),
        };
        if q.is_empty() {
            return self.notify_user("Type some words, a fandom, a relationship or a tag first.", false, cx);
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
            f.results.push(SiteResults { site, works: vec![], total: 0, page: 0, has_more: false, loading: false, error: None });
            f.results.len() - 1
        });
        let r = &mut f.results[i];
        cx.notify();
        if r.loading || !site.in_app() {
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
                match res {
                    Ok(found) => {
                        r.page = page;
                        r.total = found.total;
                        r.has_more = found.has_more;
                        let start = r.works.len();
                        r.works.extend(found.works);
                        f.place(site, start..r.works.len());
                    }
                    Err(e) => r.error = Some(format!("{e:#}")),
                }
                let quick = f.started.elapsed() < SETTLE;
                let below = |r: &SiteResults| r.loading || !r.site.in_app() || (quick && r.site as usize > site as usize);
                let i = if page > 1 { i } else { f.results.iter().position(below).unwrap_or(f.results.len()) };
                f.results.insert(i, r);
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
                    // Filters apply straight away once there is a search to redo.
                    if this.find.query.is_some() {
                        this.find(cx);
                    }
                    cx.notify();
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
        let field = |label: &'static str, input: &Entity<TextInput>| labeled(label, input.clone().into_any_element()).flex_1().min_w_0();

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
            .child(div().flex().gap_4().child(field("Fandom", &f.fandom)).child(field("Relationship", &f.relationship)))
            .child(div().flex().gap_4().child(field("Characters", &f.characters)).child(field("Tags", &f.tags)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_5()
                    .child(labeled("Rating", segmented("find-rating", ratings, &t).into_any_element()))
                    .child(labeled("Sort by", segmented("find-sort", sorts, &t).into_any_element()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(px(40.))
                            .text_size(px(14.))
                            .child(switch("find-complete", f.complete, &t).on_click(cx.listener(|this, _, _, cx| {
                                this.find.complete = !this.find.complete;
                                if this.find.query.is_some() {
                                    this.find(cx);
                                }
                                cx.notify();
                            })))
                            .child("Complete only"),
                    ),
            );

        // Which site's results to look at; also shows who is still searching.
        let tabs = (f.results.len() > 1).then(|| {
            let all = toggle_chip("find-tab-all", "All", f.only.is_none(), &t).on_click(cx.listener(|this, _, _, cx| {
                this.find.only = None;
                cx.notify();
            }));
            let of = f.results.iter().enumerate().filter(|(_, r)| r.site.in_app()).map(|(i, r)| {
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
        let results = self.results_list(cx);

        // Two children, so a search can scroll to the second.
        let column = || div().flex().flex_col().gap_6().w_full().max_w(px(840.));
        let head = div().child(large_title("Find stories", &t)).child(
            div().mt_1().text_size(px(15.)).text_color(t.muted).child("Search several fanfiction sites at once. Fill in as much or as little as you like."),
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

    /// Notes for sites that can't be searched here or failed, then the mixed results.
    fn results_list(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let f = &self.find;
        let mine = |s: SearchSite| f.only.is_none_or(|o| o == s);
        let notes = f.results.iter().filter(|r| mine(r.site)).filter_map(|r| {
            let site = r.site;
            let id = site as usize;
            if !site.in_app() {
                let url = f.query.as_ref().map(|q| site.url(q)).unwrap_or_default();
                return Some(
                    card(&t)
                        .p_5()
                        .flex()
                        .items_center()
                        .gap_5()
                        .child(div().flex_1().min_w_0().child(section_heading(site.name(), &t)).child(div().mt_1().text_size(px(14.)).text_color(t.muted).child(site.note())))
                        .child(outlined_button(("find-open", id), Some(icon::LINK), "Search in browser", &t).on_click(move |_, _, cx| cx.open_url(&url))),
                );
            }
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
        let searched = f.results.iter().filter(|r| mine(r.site) && r.site.in_app());
        let loading = searched.clone().any(|r| r.loading);
        let more: Vec<SearchSite> = searched.clone().filter(|r| r.has_more && r.error.is_none()).map(|r| r.site).collect();
        let done = !loading && searched.clone().count() > 0 && searched.clone().all(|r| r.error.is_none());
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(notes)
            .children(cards)
            .when(loading, |d| d.children((0..if shown.is_empty() { 3usize } else { 1 }).map(|i| skeleton(("find-sk", i), relative(1.).into(), 200., 20., &t))))
            .when(done && shown.is_empty(), |d| d.child(div().text_size(px(14.)).text_color(t.muted).child("No works match. Try fewer filters or other words.")))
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
        story_card(&meta_of(w), None, self.add_button(w, cx).into_any_element(), &t)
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
