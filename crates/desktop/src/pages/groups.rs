//! Library groups: sets of stories the user makes, or that a downloaded list became. A story can be
//! in several groups and is only ever stored once. The Library filters by them; the details page
//! and the selection bar put stories in them through one dialog.

use crate::assets::icon;
use crate::widgets::*;
use crate::{Fander, alpha};
use gpui::prelude::FluentBuilder;
use gpui::*;

pub enum GroupDialog {
    /// Put these stories in groups or take them out (a check per group), or make a new one.
    Pick(Vec<i64>),
    /// Name a new group (it gets the stories, if any).
    New(Vec<i64>),
    Rename(i64),
    /// Tick library stories to put them in this group (a searchable checklist).
    Add(i64),
}

impl Fander {
    pub(crate) fn open_group_dialog(&mut self, d: GroupDialog, cx: &mut Context<Self>) {
        let name = match &d {
            GroupDialog::Rename(id) => self.groups.iter().find(|g| g.id == *id).map(|g| g.name.clone()).unwrap_or_default(),
            _ => String::new(),
        };
        self.group_name.update(cx, |i, cx| i.set_text(name, cx));
        self.group_search.update(cx, |i, cx| i.set_text("", cx));
        self.group_dialog = Some(d);
        cx.notify();
    }

    /// Create or Rename pressed (or Enter in the name box).
    pub(crate) fn submit_group_name(&mut self, cx: &mut Context<Self>) {
        let name = self.group_name.read(cx).text();
        let res = {
            let lib = self.lib.lock().unwrap();
            match &self.group_dialog {
                Some(GroupDialog::New(books)) => lib.create_group(&name, None).and_then(|g| {
                    for b in books {
                        lib.add_to_group(g, *b)?;
                    }
                    Ok(Some(g))
                }),
                Some(GroupDialog::Rename(id)) => lib.rename_group(*id, &name).map(|_| None),
                _ => return,
            }
        };
        match res {
            Ok(new) => {
                // A group made from the Library's chip row opens right away.
                if let Some(g) = new.filter(|_| matches!(&self.group_dialog, Some(GroupDialog::New(b)) if b.is_empty())) {
                    self.group_filter = Some(g);
                }
                self.group_dialog = None;
                self.refresh();
            }
            Err(e) => self.notify_user(format!("{e:#}"), Tone::Error, cx),
        }
        cx.notify();
    }

    fn toggle_group(&mut self, group: i64, books: &[i64], on: bool, cx: &mut Context<Self>) {
        {
            let lib = self.lib.lock().unwrap();
            for b in books {
                let _ = if on { lib.add_to_group(group, *b) } else { lib.remove_from_group(group, *b) };
            }
        }
        self.refresh();
        cx.notify();
    }

    pub(crate) fn delete_group(&mut self, id: i64, cx: &mut Context<Self>) {
        let name = self.groups.iter().find(|g| g.id == id).map(|g| g.name.clone()).unwrap_or_default();
        self.ask(format!("Delete the group \"{name}\"?"), "Its stories stay in your library.", "Delete group", move |this, cx| {
            let res = this.lib.lock().unwrap().delete_group(id);
            if let Err(e) = res {
                return this.notify_user(format!("Couldn't delete the group: {e:#}"), Tone::Error, cx);
            }
            if this.group_filter == Some(id) {
                this.group_filter = None;
            }
            this.refresh();
            cx.notify();
        }, cx);
    }

    /// The Library's group row: All, each group (count), and New group; the open group's own actions.
    pub(crate) fn group_chips(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let open = self.group_filter.filter(|id| self.groups.iter().any(|g| g.id == *id));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(toggle_chip("grp-all", "All", open.is_none(), &t).on_click(cx.listener(|this, _, _, cx| {
                this.group_filter = None;
                cx.notify();
            })))
            .children(self.groups.iter().map(|g| {
                let id = g.id;
                toggle_chip(("grp", id as usize), format!("{} · {}", g.name, g.books.len()), open == Some(id), &t).on_click(cx.listener(move |this, _, _, cx| {
                    this.group_filter = if this.group_filter == Some(id) { None } else { Some(id) };
                    cx.notify();
                }))
            }))
            .child(
                text_button("grp-new", Some(icon::PLUS), if self.groups.is_empty() { "New group" } else { "Group" }, &t)
                    .on_click(cx.listener(|this, _, _, cx| this.open_group_dialog(GroupDialog::New(vec![]), cx))),
            )
            .when_some(open, |d, id| {
                d.child(div().w(px(1.)).h(px(24.)).mx_1().bg(t.outline))
                    .child(text_button("grp-add", Some(icon::PLUS), "Add stories", &t).on_click(cx.listener(move |this, _, _, cx| this.open_group_dialog(GroupDialog::Add(id), cx))))
                    .child(text_button("grp-rename", None, "Rename", &t).on_click(cx.listener(move |this, _, _, cx| this.open_group_dialog(GroupDialog::Rename(id), cx))))
                    .child(text_button("grp-delete", Some(icon::TRASH), "Delete group", &t).on_click(cx.listener(move |this, _, _, cx| this.delete_group(id, cx))))
            })
    }

    /// The dialog over everything, styled like Confirm.
    pub(crate) fn render_group_dialog(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let d = self.group_dialog.as_ref()?;
        let t = self.theme;
        let close = || {
            let weak = cx.entity().downgrade();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                weak.update(cx, |this, cx| {
                    this.group_dialog = None;
                    cx.notify();
                })
                .ok();
            }
        };
        let body = match d {
            GroupDialog::Pick(books) => {
                let scroll = self.scroll("grp-pick-list");
                let books = books.clone();
                let hover = alpha(t.text, 0.06);
                let rows = self.groups.iter().map(|g| {
                    let on = books.iter().all(|b| g.books.contains(b));
                    let (id, books) = (g.id, books.clone());
                    div()
                        .id(("grp-pick", g.id as usize))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded(px(12.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .child(check_box(on, &t))
                        .child(div().flex_1().min_w_0().truncate().child(g.name.clone()))
                        .child(div().text_size(px(13.)).text_color(t.muted).child(format!("{} {}", g.books.len(), if g.books.len() == 1 { "story" } else { "stories" })))
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_group(id, &books, !on, cx)))
                });
                let new_books = books.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).mb_2().child(if books.len() == 1 { "Groups".to_string() } else { format!("Groups for {} stories", books.len()) }))
                    .when(self.groups.is_empty(), |d| d.child(div().text_size(px(14.)).text_color(t.muted).child("No groups yet.")))
                    .child(div().id("grp-pick-list").max_h(px(360.)).overflow_y_scroll().track_scroll(&scroll).flex().flex_col().children(rows).child(scrollbar(&scroll, &t)))
                    .child(
                        div()
                            .mt_3()
                            .flex()
                            .justify_between()
                            .child(text_button("grp-pick-new", Some(icon::PLUS), "New group", &t).on_click(cx.listener(move |this, _, _, cx| this.open_group_dialog(GroupDialog::New(new_books.clone()), cx))))
                            .child(filled_button("grp-pick-done", None, "Done", &t).on_click(close())),
                    )
                    .into_any_element()
            }
            GroupDialog::Add(group) => {
                let scroll = self.scroll("grp-add-list");
                let group = *group;
                let Some(g) = self.groups.iter().find(|g| g.id == group) else { return None };
                let q = self.group_search.read(cx).text().trim().to_lowercase();
                let hover = alpha(t.text, 0.06);
                let rows = self.books.iter().filter(|b| crate::pages::library::matches(b, &q)).map(|b| {
                    let (id, on) = (b.id, g.books.contains(&b.id));
                    div()
                        .id(("grp-add-row", id as usize))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .rounded(px(12.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .child(check_box(on, &t))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().child(b.meta.title.clone()))
                                .child(div().truncate().text_size(px(13.)).text_color(t.muted).child(b.meta.author.clone())),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_group(group, &[id], !on, cx)))
                });
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child(format!("Add stories to {}", g.name)))
                    .child(div().flex().child(div().flex_1().child(self.group_search.clone())))
                    .child(div().id("grp-add-list").h(px(360.)).overflow_y_scroll().track_scroll(&scroll).flex().flex_col().children(rows).child(scrollbar(&scroll, &t)))
                    .child(div().flex().justify_end().child(filled_button("grp-add-done", None, "Done", &t).on_click(close())))
                    .into_any_element()
            }
            GroupDialog::New(_) | GroupDialog::Rename(_) => {
                let rename = matches!(d, GroupDialog::Rename(_));
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child(if rename { "Rename group" } else { "New group" }))
                    .child(self.group_name.clone())
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(text_button("grp-name-no", None, "Cancel", &t).on_click(close()))
                            .child(filled_button("grp-name-yes", None, if rename { "Rename" } else { "Create" }, &t).on_click(cx.listener(|this, _, _, cx| this.submit_group_name(cx)))),
                    )
                    .into_any_element()
            }
        };
        let rise = if t.reduce_motion { 0. } else { 12. };
        Some(
            div()
                .id("grp-scrim")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(alpha(t.bg, 0.6))
                .occlude()
                .on_click(close())
                .child(
                    div()
                        .id("grp-dialog")
                        .w(px(440.))
                        .p_6()
                        .rounded(px(28.))
                        .bg(t.surface_hi)
                        .shadow_lg()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(body)
                        .with_animation("grp-in", Animation::new(std::time::Duration::from_millis(220)).with_easing(ease_out), move |d, p| {
                            d.opacity(p).relative().top(px(rise * (1. - p)))
                        }),
                ),
        )
    }
}

/// The ticked or empty box of the group checklists.
fn check_box(on: bool, t: &crate::theme::Theme) -> Div {
    div()
        .size(px(22.))
        .flex_none()
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .map(|d| if on { d.bg(t.primary).child(icon(icon::CHECK, 16., t.on_primary)) } else { d.border_2().border_color(t.outline) })
}
