//! Find stories: search several fanfiction sites at once without leaving the app. Each site
//! shows its results as soon as it answers; they are added through the usual background
//! download (Activity).

use crate::assets::icon;
use crate::input::{Submit, TextInput};
use crate::widgets::*;
use crate::Fander;
use fander_core::library::Library;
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
    /// Show every result of one site; None shows the first few of each.
    only: Option<SearchSite>,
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
/// Results per site while several sites are shown together.
const PREVIEW: usize = 5;
/// Answers this quick are listed in the sites' usual order; later ones go below what is being read.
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
            scroll: ScrollHandle::new(),
        }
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
        f.started = Instant::now();
        f.results.clear();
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
                        r.works.extend(found.works);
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
        }
        let _ = self.lib.lock().unwrap().set_setting(SITES_SETTING, &names);
        if on {
            self.find_on(site, cx);
        }
        cx.notify();
    }

    pub(crate) fn render_find(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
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
        let single = f.results.len() == 1;
        let sections: Vec<_> = f.results.iter().filter(|r| f.only.is_none_or(|s| s == r.site)).map(|r| self.site_section(r, single || f.only.is_some(), cx)).collect();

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
            .child(div().flex().justify_center().px_10().pt_6().pb_16().child(column().children(tabs).children(sections)))
    }

    /// One site's part of the results: the first few, or all of them when it is shown alone.
    fn site_section(&self, r: &SiteResults, all: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let site = r.site;
        let id = site as usize;
        let url = self.find.query.as_ref().map(|q| site.url(q)).unwrap_or_default();
        let open = |label: &'static str| {
            let url = url.clone();
            outlined_button(("find-open", id), Some(icon::LINK), label, &t).on_click(move |_, _, cx| cx.open_url(&url))
        };
        if !site.in_app() {
            return card(&t)
                .p_5()
                .flex()
                .items_center()
                .gap_5()
                .child(div().flex_1().min_w_0().child(section_heading(site.name(), &t)).child(div().mt_1().text_size(px(14.)).text_color(t.muted).child(site.note())))
                .child(open("Search in browser"))
                .into_any_element();
        }
        let shown = if all { r.works.len() } else { r.works.len().min(PREVIEW) };
        let count = (r.page > 0).then(|| div().text_size(px(14.)).text_color(t.muted).child(format!("{} works", compact(r.total as i64))));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(section_heading(site.name(), &t))
                    .children(count)
                    .child(div().flex_1())
                    .child(open("Open in browser")),
            )
            .child(div().text_size(px(13.)).text_color(t.muted).child(site.note()))
            .children(r.works.iter().take(shown).map(|w| self.result_row(w, cx).into_any_element()).collect::<Vec<_>>())
            .when(r.loading, |d| d.children((0..2usize).map(|i| skeleton(("find-sk", id * 2 + i), relative(1.).into(), 150., 20., &t))))
            .children(r.error.clone().map(|msg| {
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
                    .child(tonal_button(("find-retry", id), Some(icon::REFRESH), "Try again", &t).on_click(cx.listener(move |this, _, _, cx| this.find_on(site, cx))))
            }))
            .when(!r.loading && r.error.is_none() && r.works.is_empty() && !r.has_more, |d| {
                d.child(div().text_size(px(14.)).text_color(t.muted).child("No works match here. Try fewer filters or other words."))
            })
            .when(!r.loading && r.error.is_none(), |d| {
                if !all && (r.works.len() > shown || r.has_more) {
                    d.child(div().flex().justify_center().child(tonal_button(("find-all", id), None, format!("See all from {}", site.name()), &t).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.find.only = Some(site);
                            cx.notify();
                        },
                    ))))
                } else if r.has_more {
                    d.child(div().flex().justify_center().child(
                        outlined_button(("find-more", id), None, "Load more", &t).on_click(cx.listener(move |this, _, _, cx| this.find_on(site, cx))),
                    ))
                } else {
                    d
                }
            })
            .into_any_element()
    }

    fn result_row(&self, w: &StoryInfo, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let busy = self.is_downloading(&w.url);
        let owned = self.books.iter().any(|b| b.source_url.as_deref() == Some(w.url.as_str()));
        let label = w.fandoms.first().cloned().unwrap_or_else(|| w.site.clone());
        let (url, title) = (w.url.clone(), w.title.clone());
        let id = SharedString::from(format!("find-add-{url}"));
        card(&t).p_5().flex().gap_5().child(cover(&w.title, &w.author, &label, 72., None, &t)).child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().font_family("PT Serif").text_size(px(19.)).font_weight(FontWeight::BOLD).line_clamp(2).child(w.title.clone()))
                                .child(div().text_size(px(14.)).text_color(t.muted).truncate().child(if w.fandoms.is_empty() { format!("by {}", w.author) } else { format!("by {} · {}", w.author, w.fandoms.join(", ")) })),
                        )
                        .child(
                            match (busy, owned) {
                                (true, _) => tonal_button(id.clone(), None, "Downloading…", &t).child(spinner(SharedString::from(format!("{id}-spin")), 16., t.on_secondary_container, &t)),
                                (false, true) => outlined_button(id.clone(), Some(icon::CHECK), "In library", &t),
                                (false, false) => filled_button(id.clone(), Some(icon::DOWNLOAD), "Add", &t),
                            }
                            .flex_none()
                            .when(!busy && !owned, |b| b.on_click(cx.listener(move |this, _, _, cx| this.start_download(url.clone(), title.clone(), None, cx)))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .when(!w.rating.is_empty(), |d| d.child(chip(w.rating.clone(), &t)))
                        .when(!w.status.is_empty(), |d| {
                            d.child(if w.status == "Complete" {
                                badge("Complete", t.tertiary_container, t.on_tertiary_container)
                            } else {
                                badge("In progress", t.secondary_container, t.on_secondary_container)
                            })
                        })
                        .child(div().text_size(px(13.)).text_color(t.muted).child(format!("{} words · {} chapters", compact(w.words as i64), w.chapters))),
                )
                .when(!w.summary.is_empty(), |d| {
                    d.child(div().text_size(px(14.)).line_height(relative(1.5)).text_color(t.muted).line_clamp(3).child(w.summary.replace("\n\n", " ")))
                })
                .when(!w.tags.is_empty(), |d| d.child(div().flex().flex_wrap().gap_1().children(w.tags.iter().take(8).map(|tag| chip(tag.clone(), &t))))),
        )
    }
}
