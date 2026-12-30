//! Library: a "Continue reading" card in the primary container tone, then a grid of
//! generated covers. A group opened from Lists is the same shelf with only its stories.

use crate::assets::icon;
use crate::theme::{Look, Looks, Theme, alpha};
use crate::widgets::*;
use crate::{Fander, Page};
use crate::pages::groups::GroupDialog;
use fander_core::library::{Entry, Group, Meta, split_tags};
use fander_core::source::fandom_name;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::rc::Rc;
use gpui::prelude::FluentBuilder;
use gpui::*;

/// Every word of `q` (lower case) is in the title, author, site, a tag or fandom, or the summary,
/// in any order and in any field: "kushina primetime" finds a story by its title and a character.
pub(crate) fn matches(b: &Entry, q: &str) -> bool {
    let m = &b.meta;
    let hay: Vec<String> = [&m.title, &m.author, &m.site, &m.summary].into_iter().chain(&m.tags).chain(&m.fandoms).map(|s| s.to_lowercase()).collect();
    q.split_whitespace().all(|w| hay.iter().any(|h| h.contains(w)))
}

/// What the Library and its groups show, and in what order. `library.dart` does the same: change both.
#[derive(Default)]
pub(crate) struct Shelf {
    /// The filters sheet is open.
    pub open: bool,
    /// Several of one kind widen the list, different kinds narrow it.
    pub picked: Vec<(Facet, String)>,
    /// A value of `SORTS` (remembered).
    pub sort: String,
}

/// (label, stored value). Recent is the core's own order: last opened or added first.
const SORTS: [(&str, &str); 5] = [("Recent", ""), ("Title", "title"), ("Author", "author"), ("Longest", "longest"), ("Shortest", "shortest")];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Facet {
    Reading,
    Status,
    Rating,
    Fandom,
    Site,
}

impl Facet {
    const ALL: [(Facet, &str); 5] = [(Facet::Reading, "Reading"), (Facet::Status, "Status"), (Facet::Rating, "Rating"), (Facet::Fandom, "Fandom"), (Facet::Site, "Website")];

    /// `b`'s values as its card shows them; none when the story doesn't say.
    fn of(self, b: &Entry) -> Vec<String> {
        let m = &b.meta;
        let one = |s: &str| Some(s.to_string()).filter(|s| !s.is_empty()).into_iter().collect();
        match self {
            Facet::Reading => one(match b.progress {
                p if p <= 0.0 => "Not started",
                p if p >= 0.995 => "Finished",
                _ => "Reading",
            }),
            Facet::Status => one(match m.status.as_str() {
                "" | "Complete" => &m.status,
                _ => "In progress",
            }),
            Facet::Rating => one(short_rating(&m.rating)),
            Facet::Site => one(short_site(&m.site)),
            Facet::Fandom => {
                let mut all: Vec<String> = m.fandoms.iter().map(|f| fandom_name(f)).collect();
                all.sort();
                all.dedup();
                all
            }
        }
    }

    /// The values `books` have and how many stories each: a fixed order for the few, else the most used first.
    fn choices<'a>(self, books: impl Iterator<Item = &'a Entry>) -> Vec<(String, usize)> {
        const ORDER: [&str; 10] = ["Not started", "Reading", "Finished", "Complete", "In progress", "General", "Teen", "Mature", "Explicit", "Not rated"];
        let mut n = BTreeMap::new();
        for v in books.flat_map(|b| self.of(b)) {
            *n.entry(v).or_insert(0) += 1;
        }
        let mut all: Vec<_> = n.into_iter().collect();
        all.sort_by_key(|(v, n)| (ORDER.iter().position(|o| o == v).unwrap_or(ORDER.len()), Reverse(*n)));
        all
    }
}

impl Shelf {
    fn keeps(&self, b: &Entry) -> bool {
        Facet::ALL.iter().all(|(f, _)| {
            let mut want = self.picked.iter().filter(|(g, _)| g == f).peekable();
            want.peek().is_none() || {
                let has = f.of(b);
                want.any(|(_, v)| has.contains(v))
            }
        })
    }

    fn sort(&self, books: &mut [(usize, &Entry)]) {
        match self.sort.as_str() {
            "title" => books.sort_by_cached_key(|(_, b)| b.meta.title.to_lowercase()),
            "author" => books.sort_by_cached_key(|(_, b)| (b.meta.author.is_empty(), b.meta.author.to_lowercase())),
            "longest" => books.sort_by_key(|(_, b)| Reverse(b.meta.words)),
            "shortest" => books.sort_by_key(|(_, b)| b.meta.words),
            _ => {}
        }
    }

    fn toggle(&mut self, f: Facet, value: &str) {
        match self.picked.iter().position(|(g, v)| *g == f && v == value) {
            Some(i) => _ = self.picked.remove(i),
            None => self.picked.push((f, value.to_string())),
        }
    }
}

/// Label printed at the top of a cover: first fandom, else the site.
pub fn cover_label(b: &fander_core::library::Meta) -> String {
    b.fandoms.first().cloned().unwrap_or_else(|| b.site.clone())
}

/// "AO3" is what readers call it; other site names are short already.
pub fn short_site(site: &str) -> &str {
    if site == "Archive of Our Own" { "AO3" } else { site }
}

/// AO3's ratings in a word ("Teen And Up Audiences" -> "Teen"); other sites' as they are.
pub fn short_rating(rating: &str) -> &str {
    match rating {
        "General Audiences" => "General",
        "Teen And Up Audiences" => "Teen",
        "Not Rated" => "Not rated",
        r => r,
    }
}

/// "2016-03-16" as "16 Mar 2016"; anything else as it is.
pub fn day_label(ymd: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let parts: Vec<&str> = ymd.split('-').collect();
    match parts[..] {
        [y, m, d] => match (y.parse::<u32>(), m.parse::<usize>(), d.parse::<u32>()) {
            (Ok(y), Ok(m @ 1..=12), Ok(d)) => format!("{d} {} {y}", MONTHS[m - 1]),
            _ => ymd.to_string(),
        },
        _ => ymd.to_string(),
    }
}

/// Site, status and rating, one pill family.
pub fn badges(m: &Meta, t: &Theme) -> Vec<Div> {
    let mut out = vec![];
    if !m.site.is_empty() {
        out.push(badge(short_site(&m.site).to_string(), t.primary_container, t.on_primary_container, &t));
    }
    out.extend(status_badge(&m.status, t));
    if !m.rating.is_empty() {
        // Green for all ages, amber for Mature, red for Explicit (the cover hues say the same).
        let (bg, fg) = match short_rating(&m.rating) {
            "General" => (t.success_container, t.on_success_container),
            "Mature" => (t.warning_container, t.on_warning_container),
            "Explicit" => (t.danger_container, t.on_danger_container),
            _ => (t.surface_hi, t.muted),
        };
        out.push(badge(short_rating(&m.rating).to_string(), bg, fg, &t));
    }
    out
}

pub fn status_badge(status: &str, t: &Theme) -> Option<Div> {
    match status {
        "" => None,
        "Complete" => Some(badge("Complete", t.tertiary_container, t.on_tertiary_container, &t)),
        _ => Some(badge("In progress", t.secondary_container, t.on_secondary_container, &t)),
    }
}

/// Wide card with everything a story can say at a glance: library list rows and search results.
/// `actions` sits at the top right; `more` facts (a search result's kudos, hits…) follow words and chapters.
pub fn story_card(m: &Meta, progress: Option<f32>, more: Vec<String>, actions: AnyElement, t: &Theme) -> Div {
    let (rels, tags) = split_tags(&m.tags);
    let mut facts = vec![format!("{} words", compact(m.words)), format!("{} {}", m.chapters, if m.chapters == 1 { "chapter" } else { "chapters" })];
    facts.extend(progress.map(|p| percent_label(p as f64)));
    facts.extend(more);
    let more = tags.len().saturating_sub(10);
    card(t)
        .p_5()
        .flex()
        .gap_5()
        .child(cover(m, 80., progress, t))
        .child(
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
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .flex_1()
                                .min_w_0()
                                .children(badges(m, t)),
                        )
                        .child(actions),
                )
                .child(div().font_family(t.title_font()).text_size(px(20.)).font_weight(FontWeight::BOLD).line_height(relative(1.2)).line_clamp(2).child(m.title.clone()))
                .child(div().text_size(px(14.)).text_color(t.muted).truncate().child(if m.author.is_empty() { "Unknown author".to_string() } else { format!("by {}", m.author) }))
                .when(!m.fandoms.is_empty(), |d| d.child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).truncate().child(m.fandoms.join(", "))))
                .child(div().text_size(px(13.)).text_color(t.muted).child(facts.join(" · ")))
                .when(!rels.is_empty(), |d| {
                    d.child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(t.muted).line_clamp(2).child(rels.iter().map(|r| r.as_str()).collect::<Vec<_>>().join(" · ")))
                })
                .when(!m.summary.trim().is_empty(), |d| {
                    d.child(div().text_size(px(14.)).line_height(relative(1.5)).text_color(t.muted).line_clamp(3).child(m.summary.replace("\n\n", " ")))
                })
                .when(!tags.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .children(tags.iter().take(10).map(|tag| chip((*tag).clone(), t)))
                            .when(more > 0, |d| d.child(chip(format!("+{more} more"), t))),
                    )
                }),
        )
}

/// Round check shown on a story while selecting.
fn select_mark(picked: bool, t: &Theme) -> Div {
    div()
        .flex_none()
        .size(px(28.))
        .rounded(t.full())
        .flex()
        .items_center()
        .justify_center()
        .map(|d| if picked { d.bg(t.primary) } else { d.bg(alpha(t.bg, 0.86)).border_2().border_color(t.outline) })
        .when(picked, |d| d.child(icon(icon::CHECK, 16., t.on_primary)))
}

pub(crate) fn percent_label(p: f64) -> String {
    match p {
        p if p <= 0.0 => "New".into(),
        p if p >= 0.995 => "Finished".into(),
        p => format!("{}%", (p * 100.).round() as i64),
    }
}

impl Fander {
    pub(crate) fn render_library(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_shelf(None, cx)
    }

    /// Every story, or only `group`'s (titled with its name, with Back to Lists and its own actions).
    pub(crate) fn render_shelf(&mut self, group: Option<Group>, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let q = self.search.read(cx).text().trim().to_lowercase();
        let on = self.shelf.picked.len();
        let narrowed = !q.is_empty() || on > 0;
        let here = |b: &Entry| group.as_ref().is_none_or(|g| g.books.contains(&b.id));
        let mut shown: Vec<(usize, &Entry)> = self.books.iter().enumerate().filter(|(_, b)| here(b) && matches(b, &q) && self.shelf.keeps(b)).collect();
        self.shelf.sort(&mut shown);
        let sheet = self.shelf.open.then(|| self.shelf_sheet(self.books.iter().filter(|b| here(b)).collect(), shown.len(), cx));
        let hero = self.books.iter().find(|b| b.progress > 0.0 && b.progress < 0.995).filter(|_| !narrowed && self.selected.is_none() && group.is_none()).cloned();
        let shown_ids: Vec<i64> = shown.iter().map(|(_, b)| b.id).collect();

        let header = if let Some(sel) = &self.selected {
            self.selection_bar(sel, shown_ids.clone(), cx)
        } else if let Some(g) = &group {
            let (id, n) = (g.id, g.books.len());
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().flex().ml(px(-12.)).child(text_button("shelf-back", Some(icon::BACK), "Lists", &t).on_click(cx.listener(|this, _, _, cx| this.open_group(None, cx)))))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_6()
                        .child(div().min_w_0().child(large_title(g.name.clone(), &t)).child(div().mt_1().text_size(px(14.)).text_color(t.muted).child(format!("{n} {}", if n == 1 { "story" } else { "stories" }))))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_3()
                                .child(div().w(px(300.)).child(self.search.clone()))
                                .when(n > 0, |d| {
                                    d.child(outlined_button("shelf-select", Some(icon::CHECK), "Select", &t).on_click(cx.listener(|this, _, _, cx| {
                                        this.selected = Some(vec![]);
                                        cx.notify();
                                    })))
                                })
                                .child(filled_button("shelf-add", Some(icon::PLUS), "Add stories", &t).on_click(cx.listener(move |this, _, _, cx| this.open_group_dialog(GroupDialog::Add(id), cx))))
                                .child(text_button("shelf-rename", None, "Rename", &t).on_click(cx.listener(move |this, _, _, cx| this.open_group_dialog(GroupDialog::Rename(id), cx))))
                                .child(text_button("shelf-delete", Some(icon::TRASH), "Delete group", &t).on_click(cx.listener(move |this, _, _, cx| this.delete_group(id, cx)))),
                        ),
                )
        } else {
            div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_6()
            .child(
                div().child(large_title("Library", &t)).child(div().mt_1().text_size(px(14.)).text_color(t.muted).child(format!("{} {}", self.books.len(), if self.books.len() == 1 { "story" } else { "stories" }))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(300.)).child(self.search.clone()))
                    .when(!self.books.is_empty(), |d| {
                        d.child(outlined_button("lib-select", Some(icon::CHECK), "Select", &t).on_click(cx.listener(|this, _, _, cx| {
                            this.selected = Some(vec![]);
                            cx.notify();
                        })))
                    })
                    .child(tonal_button("lib-import", Some(icon::IMPORT), "Import", &t).on_click(cx.listener(|this, _, _, cx| this.import_files(cx))))
                    .child(filled_button("lib-add", Some(icon::PLUS), "Add story", &t).on_click(cx.listener(|this, _, _, cx| this.go(Page::Find, cx)))),
            )
        };

        let body = if self.books.is_empty() && group.is_none() {
            self.empty_library(cx).into_any_element()
        } else if shown.is_empty() {
            div()
                .pt_16()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(icon(if narrowed { icon::SEARCH } else { icon::FOLDER }, 28., t.subtle))
                .child(div().text_color(t.muted).child(match (q.is_empty(), on) {
                    (true, 0) => "Nothing in this group yet. Use Add stories to put some in.".to_string(),
                    (true, _) => "No stories match these filters.".to_string(),
                    (false, 0) => format!("No stories match \"{q}\"."),
                    (false, _) => format!("No stories match \"{q}\" with these filters."),
                }))
                .into_any_element()
        } else {
            let mut cards = Vec::with_capacity(shown.len());
            for (ix, b) in shown {
                cards.push(if self.library_list { self.book_row(ix, b, cx) } else { self.book_card(ix, b, cx) });
            }
            if self.library_list {
                div().flex().flex_col().gap_3().children(cards).into_any_element()
            } else {
                div().flex().flex_wrap().gap_x(px(28.)).gap_y(px(36.)).children(cards).into_any_element()
            }
        };
        let weak = cx.entity().downgrade();
        let view = |list: bool| -> Handler {
            let weak = weak.clone();
            Rc::new(move |_, cx| {
                weak.update(cx, |this, cx| {
                    this.library_list = list;
                    let _ = this.lib.lock().unwrap().set_setting("library_view", if list { "list" } else { "gallery" });
                    cx.notify();
                })
                .ok();
            })
        };
        let views = segmented("lib-view", vec![("Gallery".into(), !self.library_list, view(false)), ("List".into(), self.library_list, view(true))], &t);
        let count = shown_ids.len();
        let filters = filters_chip("lib-filters", on, &t).on_click(cx.listener(|this, _, _, cx| {
            this.shelf.open = !this.shelf.open;
            cx.notify();
        }));
        // What is on, each removable without opening the sheet.
        let active = (on > 0).then(|| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(self.shelf.picked.iter().cloned().enumerate().map(|(i, (f, v))| {
                    active_chip(("lib-on", i), v.clone(), &t).on_click(cx.listener(move |this, _, _, cx| {
                        this.shelf.toggle(f, &v);
                        cx.notify();
                    }))
                }))
                .child(self.clear_shelf("lib-clear", cx).h(px(32.)))
        });

        let top = back_to_top("lib-top", &self.library_scroll, &t);
        div().relative().size_full().children(top).child(div().id("library").size_full().overflow_y_scroll().track_scroll(&self.library_scroll).on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify())).child(page(
            div()
                .flex()
                .flex_col()
                .gap_8()
                .child(header)
                .when_some(hero, |d, b| d.child(div().flex().flex_col().gap_4().child(section_heading("Continue reading", &t)).child(self.hero(&b, cx))))
                .when(!self.books.is_empty() && (!shown_ids.is_empty() || narrowed), |d| {
                    let heading = match (&group, narrowed) {
                        (_, true) => format!("{count} found"),
                        (Some(_), false) => "Stories".to_string(),
                        (None, false) => "All stories".to_string(),
                    };
                    let row = div().flex().items_center().justify_between().child(section_heading(heading, &t)).child(div().flex().items_center().gap_3().child(filters).child(views));
                    d.child(div().flex().flex_col().gap_4().child(row).children(active))
                })
                .child(body),
        )).child(scrollbar(&self.library_scroll, &t))).children(sheet)
    }

    fn clear_shelf(&self, id: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        text_button(id, None, "Clear all", &self.theme).on_click(cx.listener(|this, _, _, cx| {
            this.shelf.picked.clear();
            cx.notify();
        }))
    }

    /// Order and filters, with only the values `books` have; each choice applies at once.
    fn shelf_sheet(&self, books: Vec<&Entry>, found: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let part = |label: &'static str, chips: Vec<Stateful<Div>>| {
            div().flex().flex_col().gap_2().child(group_label(label, &t)).child(div().flex().flex_wrap().gap_2().children(chips))
        };
        let sorts = SORTS.into_iter().enumerate().map(|(i, (label, value))| {
            toggle_chip(("shelf-sort", i), label, self.shelf.sort == value, &t).on_click(cx.listener(move |this, _, _, cx| {
                this.shelf.sort = value.to_string();
                let _ = this.lib.lock().unwrap().set_setting("library_sort", value);
                cx.notify();
            }))
        });
        let mut body = div().px_6().pb_6().flex().flex_col().gap_5().child(part("Sort by", sorts.collect()));
        for (f, label) in Facet::ALL {
            let chips: Vec<_> = f
                .choices(books.iter().copied())
                .into_iter()
                .enumerate()
                .map(|(i, (v, n))| {
                    let on = self.shelf.picked.iter().any(|(g, p)| *g == f && *p == v);
                    toggle_chip((label, i), format!("{} · {n}", truncate(&v, 44)), on, &t).on_click(cx.listener(move |this, _, _, cx| {
                        this.shelf.toggle(f, &v);
                        cx.notify();
                    }))
                })
                .collect();
            if !chips.is_empty() {
                body = body.child(part(label, chips));
            }
        }
        let shut = |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
            this.shelf.open = false;
            cx.notify();
        };
        let clear = (!self.shelf.picked.is_empty()).then(|| self.clear_shelf("shelf-clear", cx));
        let close = icon_button("shelf-x", icon::CLOSE, &t).on_click(cx.listener(shut));
        let go = filled_button("shelf-go", None, format!("Show {found} {}", if found == 1 { "story" } else { "stories" }), &t).on_click(cx.listener(shut));
        filter_sheet(clear, close, &self.scroll("shelf-sheet"), body, go, &t)
    }

    fn hero(&self, b: &Entry, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let id = b.id;
        // Brutalist's primary container is the button's own color, so its hero takes the secondary one.
        let (bg, on, bar) = if t.look == Look::Brutalist { (t.secondary_container, t.on_secondary_container, t.on_secondary_container) } else { (t.primary_container, t.on_primary_container, t.primary) };
        div()
            .flex()
            .items_center()
            .gap_8()
            .p_6()
            .rounded(t.r(28.))
            .outlined(&t)
            .bg(bg)
            .text_color(on)
            .child(cover(&b.meta, 118., Some(b.progress as f32), &t))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_family(t.title_font()).text_size(px(28.)).font_weight(FontWeight::BOLD).line_height(relative(1.15)).line_clamp(2).child(b.meta.title.clone()))
                    .child(div().text_size(px(15.)).text_color(alpha(on, 0.75)).child(b.meta.author.clone()))
                    .child(
                        div()
                            .mt_3()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(div().w(px(260.)).child(progress_bar(b.progress as f32, bar, alpha(on, 0.14), 6.)))
                            .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(format!(
                                "Chapter {} of {} · {}",
                                b.chapter + 1,
                                b.meta.chapters.max(1),
                                percent_label(b.progress)
                            ))),
                    )
                    .child(
                        div().mt_4().flex().child(
                            filled_button("hero-resume", Some(icon::PLAY), "Resume", &t).on_click(cx.listener(move |this, _, _, cx| this.open_book(id, cx))),
                        ),
                    ),
            )
    }

    fn book_card(&self, ix: usize, b: &Entry, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme;
        let (id, title, url) = (b.id, b.meta.title.clone(), b.source_url.clone());
        let updating = url.as_ref().is_some_and(|u| self.is_downloading(u));
        let selecting = self.selected.is_some();
        let picked = self.selected.as_ref().is_some_and(|s| s.contains(&id));
        let w = 168.;
        let action = |id: (&'static str, usize), ic: &'static str, tip: &'static str| {
            div()
                .id(id)
                .size(px(32.))
                .rounded(t.ctl())
                .flex()
                .items_center()
                .justify_center()
                .bg(alpha(t.bg, 0.86))
                .hover(move |s| s.bg(t.surface_top))
                .cursor_pointer()
                .tooltip(move |_, cx| cx.new(|_| Tip(tip)).into())
                .child(icon(ic, 16., t.text))
        };
        let status = match b.meta.status.as_str() {
            "Complete" => Some(badge("Complete", t.tertiary_container, t.on_tertiary_container, &t)),
            "In progress" => Some(badge("WIP", t.secondary_container, t.on_secondary_container, &t)),
            _ => None,
        };
        div()
            .id(("book", ix))
            .group("card")
            .w(px(w))
            .flex()
            .flex_col()
            .gap(px(6.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| this.pick_or_open(id, e.modifiers().control || e.modifiers().shift, cx)))
            .child(
                div()
                    .relative()
                    .mb_1()
                    .rounded(t.r(12.))
                    .group_hover("card", |s| if t.look == Look::Brutalist { s.shadow(t.hard_shadow(4.)) } else { s.shadow_lg() })
                    .child(cover(&b.meta, w, Some(b.progress as f32), &t))
                    .when(updating, |d| {
                        d.child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(t.r(12.))
                                .bg(alpha(t.bg, 0.72))
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(spinner(("upd-spin", ix), 28., t.primary, &t))
                                .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("Updating…")),
                        )
                    })
                    .when(selecting, |d| {
                        d.when(picked, |d| d.child(div().absolute().inset_0().rounded(t.r(12.)).border_4().border_color(t.primary).bg(alpha(t.primary, 0.16))))
                            .child(select_mark(picked, &t).absolute().top_2().left_2())
                    })
                    .when(!updating && !selecting, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top_2()
                                .right_2()
                                .flex()
                                .gap_1()
                                .opacity(0.)
                                .group_hover("card", |s| s.opacity(1.))
                                .child(action(("info", ix), icon::INFO, "About this story").on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.go(Page::Details(id), cx);
                                })))
                                .when_some(url, |d, url| {
                                    d.child(action(("upd", ix), icon::REFRESH, "Check for new chapters").on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.update_book(url.clone(), title.clone(), cx);
                                    })))
                                })
                                .child(action(("del", ix), icon::TRASH, "Delete").on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.delete_books(vec![id], cx);
                                }))),
                        )
                    }),
            )
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).line_height(relative(1.25)).line_clamp(2).child(b.meta.title.clone()))
            .child(div().text_size(px(13.)).text_color(t.muted).truncate().child(if b.meta.author.is_empty() {
                "Unknown author".to_string()
            } else {
                b.meta.author.clone()
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.))
                    .text_color(t.muted)
                    .child(format!("{} ch · {}", b.meta.chapters, compact(b.meta.words)))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if b.progress > 0.0 { t.primary } else { t.muted })
                            .child(percent_label(b.progress)),
                    ),
            )
            .child(div().flex().gap_1().mt_1().overflow_hidden().children(status).children(b.meta.tags.iter().take(2).map(|tag| chip(truncate(tag, 16), &t))))
    }

    /// Selecting: toggles the story; otherwise opens it, or with Ctrl/Shift starts selecting with it.
    fn pick_or_open(&mut self, id: i64, multi: bool, cx: &mut Context<Self>) {
        if multi && self.selected.is_none() {
            self.selected = Some(vec![]);
        }
        match self.selected.as_mut() {
            Some(sel) => {
                match sel.iter().position(|x| *x == id) {
                    Some(i) => _ = sel.remove(i),
                    None => sel.push(id),
                }
                cx.notify();
            }
            None => self.open_book(id, cx),
        }
    }

    /// List view: the wide card, with the grid card's actions always shown.
    fn book_row(&self, ix: usize, b: &Entry, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme;
        let (id, title, url) = (b.id, b.meta.title.clone(), b.source_url.clone());
        let updating = url.as_ref().is_some_and(|u| self.is_downloading(u));
        let picked = self.selected.as_ref().is_some_and(|s| s.contains(&id));
        let action = |id: (&'static str, usize), ic: &'static str, tip: &'static str| icon_button(id, ic, &t).tooltip(move |_, cx| cx.new(|_| Tip(tip)).into());
        let actions = if self.selected.is_some() {
            select_mark(picked, &t).into_any_element()
        } else if updating {
            div().flex().items_center().gap_2().text_size(px(13.)).text_color(t.muted).child(spinner(("row-spin", ix), 18., t.primary, &t)).child("Updating…").into_any_element()
        } else {
            div()
                .flex()
                .flex_none()
                .mt(px(-8.))
                .mr(px(-8.))
                .child(action(("row-info", ix), icon::INFO, "About this story").on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.go(Page::Details(id), cx);
                })))
                .when_some(url, |d, url| {
                    d.child(action(("row-upd", ix), icon::REFRESH, "Check for new chapters").on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.update_book(url.clone(), title.clone(), cx);
                    })))
                })
                .child(action(("row-del", ix), icon::TRASH, "Delete").on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.delete_books(vec![id], cx);
                })))
                .into_any_element()
        };
        let hover = t.edge_hover();
        story_card(&b.meta, Some(b.progress as f32), vec![], actions, &t)
            .id(("row", ix))
            .cursor_pointer()
            .border(t.edge().0)
            .border_color(t.edge().1)
            .hover(move |s| s.border_color(hover))
            .when(picked, |d| d.border_2().border_color(t.primary))
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| this.pick_or_open(id, e.modifiers().control || e.modifiers().shift, cx)))
    }

    /// Replaces the header while selecting: count, select all, and the bulk actions.
    fn selection_bar(&self, sel: &[i64], shown: Vec<i64>, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let n = sel.len();
        let all = shown.iter().all(|id| sel.contains(id));
        let updatable: Vec<(String, String)> =
            self.books.iter().filter(|b| sel.contains(&b.id)).filter_map(|b| Some((b.source_url.clone()?, b.meta.title.clone()))).collect();
        let danger_hover = crate::theme::mix(t.danger_container, t.on_danger_container, 0.08);
        div()
            .flex()
            .items_center()
            .gap_3()
            .h(px(72.))
            .px_4()
            .rounded(t.r(20.))
            .bg(t.secondary_container)
            .text_color(t.on_secondary_container)
            .child(icon_button("sel-close", icon::CLOSE, &t).on_click(cx.listener(|this, _, _, cx| {
                this.selected = None;
                cx.notify();
            })))
            .child(div().flex_1().text_size(px(18.)).font_weight(FontWeight::BOLD).child(match n {
                0 => "Select stories".to_string(),
                1 => "1 selected".to_string(),
                n => format!("{n} selected"),
            }))
            .child(text_button("sel-all", None, if all { "Select none" } else { "Select all" }, &t).on_click(cx.listener(move |this, _, _, cx| {
                this.selected = Some(if all { vec![] } else { shown.clone() });
                cx.notify();
            })))
            .when(n > 0, |d| {
                let ids = sel.to_vec();
                d.child(outlined_button("sel-group", Some(icon::FOLDER), "Add to group", &t).on_click(cx.listener(move |this, _, _, cx| {
                    this.open_group_dialog(crate::pages::groups::GroupDialog::Pick(ids.clone()), cx)
                })))
            })
            .when(!updatable.is_empty(), |d| {
                d.child(outlined_button("sel-update", Some(icon::REFRESH), "Update", &t).on_click(cx.listener(move |this, _, _, cx| {
                    for (url, title) in updatable.clone() {
                        this.update_book(url, title, cx);
                    }
                    this.selected = None;
                    this.notify_user("Updating in the background. Follow it in Activity.", Tone::Warn, cx);
                })))
            })
            .when(n > 0, |d| {
                let ids = sel.to_vec();
                d.child(
                    filled_button("sel-delete", None, "Delete", &t)
                        .bg(t.danger_container)
                        .text_color(t.on_danger_container)
                        .hover(move |s| s.bg(danger_hover))
                        .on_click(cx.listener(move |this, _, _, cx| this.delete_books(ids.clone(), cx))),
                )
            })
    }

    fn empty_library(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        div().pt_16().flex().justify_center().child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .max_w(px(440.))
                .child(icon(icon::MARK, 72., t.primary))
                .child(div().mt_2().text_size(px(24.)).font_weight(FontWeight::BOLD).child("Your shelf is empty"))
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(t.muted)
                        .text_center()
                        .child("Paste a link from AO3 or FanFiction.net, or import EPUB, HTML and TXT files you already have."),
                )
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .mt_3()
                        .child(filled_button("empty-add", Some(icon::PLUS), "Add a story", &t).on_click(cx.listener(|this, _, _, cx| this.go(Page::Find, cx))))
                        .child(outlined_button("empty-import", Some(icon::IMPORT), "Import files", &t).on_click(cx.listener(|this, _, _, cx| this.import_files(cx)))),
                ),
        )
    }
}

/// Plain tooltip view.
pub struct Tip(pub &'static str);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *cx.global::<crate::theme::Theme>();
        div().px_2().py_1().rounded(t.r(6.)).bg(t.text).text_color(t.bg).text_size(px(12.)).font_family(t.ui_font()).child(self.0)
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn search_words_match_in_any_order_and_field() {
        let meta = Meta { title: "Primetime".into(), author: "BitterNTR".into(), tags: vec!["Uzumaki Kushina".into()], summary: "A news reporter.".into(), ..Default::default() };
        let b = Entry { id: 1, meta, source_url: None, path: Default::default(), chapter: 0, block: 0, progress: 0. };
        for q in ["", "primetime", "kushina primetime", "bitterntr reporter", "UZUMAKI"] {
            assert!(matches(&b, &q.to_lowercase()), "{q}");
        }
        assert!(!matches(&b, "kushina minato"), "every word must match");
    }

    #[::core::prelude::v1::test]
    fn shelf_filters_and_sorts() {
        let book = |id, title: &str, status: &str, fandoms: &[&str], words, progress| Entry {
            id,
            meta: Meta { title: title.into(), status: status.into(), fandoms: fandoms.iter().map(|f| f.to_string()).collect(), words, ..Default::default() },
            source_url: None,
            path: Default::default(),
            chapter: 0,
            block: 0,
            progress,
        };
        let books = [
            book(1, "beta", "Complete", &["Naruto (Anime & Manga)", "Bleach"], 10, 0.5),
            book(2, "Alpha", "In progress", &["Naruto"], 30, 1.0),
            book(3, "Gamma", "", &["Bleach"], 20, 0.0),
        ];
        let show = |picked: &[(Facet, &str)], sort: &str| {
            let shelf = Shelf { open: false, picked: picked.iter().map(|(f, v)| (*f, v.to_string())).collect(), sort: sort.into() };
            let mut out: Vec<_> = books.iter().enumerate().filter(|(_, b)| shelf.keeps(b)).collect();
            shelf.sort(&mut out);
            out.iter().map(|(_, b)| b.id).collect::<Vec<_>>()
        };
        assert_eq!(show(&[], ""), [1, 2, 3]);
        assert_eq!(show(&[(Facet::Fandom, "Naruto")], ""), [1, 2], "one fandom under two sites' names");
        assert_eq!(show(&[(Facet::Reading, "Reading"), (Facet::Reading, "Finished")], ""), [1, 2], "any of one kind");
        assert_eq!(show(&[(Facet::Fandom, "Bleach"), (Facet::Status, "Complete")], ""), [1], "all kinds");
        assert_eq!(show(&[], "title"), [2, 1, 3], "case doesn't matter");
        assert_eq!(show(&[], "longest"), [2, 3, 1]);
        assert_eq!(Facet::Fandom.choices(books.iter()), [("Bleach".to_string(), 2), ("Naruto".to_string(), 2)]);
        assert_eq!(Facet::Reading.choices(books.iter()).iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["Not started", "Reading", "Finished"]);
    }
}
