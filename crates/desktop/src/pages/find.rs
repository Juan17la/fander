//! Find stories: search AO3 by words, fandom and tags without leaving the app. Results add
//! to the library through the usual background download (Activity).

use crate::assets::icon;
use crate::input::{Submit, TextInput};
use crate::widgets::*;
use crate::Fander;
use fander_core::source::{self, Ao3Search, StoryInfo};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::rc::Rc;

pub struct FindState {
    pub words: Entity<TextInput>,
    pub fandom: Entity<TextInput>,
    pub tags: Entity<TextInput>,
    rating: &'static str,
    complete: bool,
    sort: &'static str,
    results: Vec<StoryInfo>,
    total: u64,
    page: u32,
    has_more: bool,
    loading: bool,
    error: Option<String>,
    searched: bool,
}

impl FindState {
    pub fn new(cx: &mut Context<Fander>) -> Self {
        let field = |hint: &str, ic: Option<&'static str>, cx: &mut Context<Fander>| {
            let input = cx.new(|cx| {
                let i = TextInput::new(hint, cx);
                if let Some(ic) = ic { i.leading(ic) } else { i }
            });
            cx.subscribe(&input, |this, _, _: &Submit, cx| this.find(false, cx)).detach();
            input
        };
        Self {
            words: field("Words to look for, e.g. time travel kakashi", Some(icon::SEARCH), cx),
            fandom: field("Fandom, e.g. Naruto", None, cx),
            tags: field("Tags, comma-separated, e.g. Fluff, Slow Burn", None, cx),
            rating: "",
            complete: false,
            sort: "_score",
            results: vec![],
            total: 0,
            page: 0,
            has_more: false,
            loading: false,
            error: None,
            searched: false,
        }
    }
}

const RATINGS: [(&str, &str); 5] = [("Any", ""), ("General", "10"), ("Teen", "11"), ("Mature", "12"), ("Explicit", "13")];
const SORTS: [(&str, &str); 4] = [("Best match", "_score"), ("Kudos", "kudos_count"), ("Updated", "revised_at"), ("Words", "word_count")];

impl Fander {
    /// `more` loads the next page under the current results; otherwise starts a new search.
    fn find(&mut self, more: bool, cx: &mut Context<Self>) {
        let f = &mut self.find;
        if f.loading {
            return;
        }
        let q = Ao3Search {
            words: f.words.read(cx).text(),
            fandom: f.fandom.read(cx).text(),
            tags: f.tags.read(cx).text(),
            rating: f.rating.into(),
            complete_only: f.complete,
            sort: f.sort.into(),
            page: if more { f.page + 1 } else { 1 },
        };
        if q.words.trim().is_empty() && q.fandom.trim().is_empty() && q.tags.trim().is_empty() {
            return;
        }
        if !more {
            f.results.clear();
        }
        f.loading = true;
        f.error = None;
        f.searched = true;
        cx.notify();
        let cookie = self.ao3_cookie();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { source::search_ao3(&q, cookie.as_deref()).map(|r| (q.page, r)) }).await;
            this.update(cx, |this, cx| {
                let f = &mut this.find;
                f.loading = false;
                match res {
                    Ok((page, r)) => {
                        f.page = page;
                        f.total = r.total;
                        f.has_more = r.has_more;
                        f.results.extend(r.works);
                    }
                    Err(e) => f.error = Some(format!("{e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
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
                    if this.find.searched {
                        this.find(false, cx);
                    }
                    cx.notify();
                })
                .ok();
            })
        };
        let f = &self.find;
        let loading = f.loading;
        let ratings = RATINGS.iter().map(|&(label, id)| (label.into(), f.rating == id, pick(Rc::new(move |f| f.rating = id)))).collect();
        let sorts = SORTS.iter().map(|&(label, col)| (label.into(), f.sort == col, pick(Rc::new(move |f| f.sort = col)))).collect();

        let form = card(&t)
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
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
                            .on_click(cx.listener(|this, _, _, cx| this.find(false, cx))),
                    ),
            )
            .child(div().flex().gap_3().child(div().flex_1().child(f.fandom.clone())).child(div().flex_1().child(f.tags.clone())))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(segmented("find-rating", ratings, &t))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(14.))
                            .child(switch("find-complete", f.complete, &t).on_click(cx.listener(|this, _, _, cx| {
                                this.find.complete = !this.find.complete;
                                if this.find.searched {
                                    this.find(false, cx);
                                }
                                cx.notify();
                            })))
                            .child("Complete only"),
                    ),
            )
            .child(div().flex().items_center().gap_3().child(div().text_size(px(13.)).text_color(t.muted).child("Sort by")).child(segmented("find-sort", sorts, &t)));

        let summary = (f.searched && !f.results.is_empty()).then(|| {
            div().text_size(px(14.)).text_color(t.muted).child(format!("{} works on AO3 · showing {}", compact(f.total as i64), f.results.len()))
        });
        let error = f.error.clone().map(|msg| {
            div()
                .flex()
                .gap_4()
                .p_6()
                .rounded(px(20.))
                .bg(t.danger_container)
                .text_color(t.on_danger_container)
                .child(icon(icon::WARNING, 22., t.on_danger_container))
                .child(div().flex().flex_col().gap_1().child(div().font_weight(FontWeight::BOLD).child("Search failed")).child(div().text_size(px(14.)).child(msg)))
        });
        let empty = (f.searched && !loading && f.error.is_none() && f.results.is_empty())
            .then(|| div().p_6().text_color(t.muted).child("No works match. Try fewer tags or other words."));
        let waiting = loading.then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().text_size(px(13.)).text_color(t.muted).child("AO3 is slow to search: this can take up to a minute."))
                .children((0..3usize).map(|i| skeleton(("find-sk", i), relative(1.).into(), 150., 20., &t)))
        });
        let more = (f.has_more && !loading && !f.results.is_empty())
            .then(|| div().flex().justify_center().child(outlined_button("find-more", None, "Load more", &t).on_click(cx.listener(|this, _, _, cx| this.find(true, cx)))));
        let rows: Vec<_> = f.results.clone().into_iter().enumerate().map(|(i, w)| self.result_row(i, w, cx).into_any_element()).collect();

        div().id("find").size_full().overflow_y_scroll().child(
            div().flex().justify_center().px_10().pt_10().pb_16().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .w_full()
                    .max_w(px(840.))
                    .child(
                        div().child(large_title("Find stories", &t)).child(
                            div()
                                .mt_1()
                                .text_size(px(15.))
                                .text_color(t.muted)
                                .child("Search Archive of Our Own by words, fandom and tags. For FanFiction.net and other sites, paste a link in Add story."),
                        ),
                    )
                    .child(form)
                    .children(error)
                    .children(summary)
                    .child(div().flex().flex_col().gap_3().children(rows))
                    .children(empty)
                    .children(waiting)
                    .children(more),
            ),
        )
    }

    fn result_row(&self, i: usize, w: StoryInfo, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let busy = self.is_downloading(&w.url);
        let owned = self.books.iter().any(|b| b.source_url.as_deref() == Some(w.url.as_str()));
        let label = w.fandoms.first().cloned().unwrap_or_else(|| w.site.clone());
        let (url, title) = (w.url.clone(), w.title.clone());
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
                                .child(div().text_size(px(14.)).text_color(t.muted).truncate().child(format!("by {} · {}", w.author, w.fandoms.join(", ")))),
                        )
                        .child(
                            match (busy, owned) {
                                (true, _) => tonal_button(("find-add", i), None, "Downloading…", &t).child(spinner(("find-add-spin", i), 16., t.on_secondary_container, &t)),
                                (false, true) => outlined_button(("find-add", i), Some(icon::CHECK), "In library", &t),
                                (false, false) => filled_button(("find-add", i), Some(icon::DOWNLOAD), "Add", &t),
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
