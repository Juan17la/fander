//! Fander desktop: GPUI shell over fander-core. App state, navigation and shared actions
//! live here; each page renders from its own module.
// Release builds on Windows open no console window next to the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod assets;
mod input;
mod media;
mod pages;
mod theme;
mod widgets;

use assets::icon;
use fander_core::library::{Entry, Incoming, Library};
use fander_core::translate::Translator;
use fander_core::tts::{self, Speaker};
use gpui::prelude::FluentBuilder;
use gpui::*;
use input::TextInput;
use pages::download::DownloadState;
use pages::find::FindState;
use pages::onboarding::OnboardingState;
use pages::reader::Reader;
use pages::settings::SettingsState;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use theme::{Looks, Prefs, Theme, alpha};
use widgets::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Onboarding,
    Library,
    /// Search AO3 and Wattpad, or add a story by link.
    Find,
    /// The user's AO3 lists, their groups, and AO3's collections.
    Lists,
    Activity,
    Settings,
    /// "Your reading": stats per year, and Rewind.
    Stats,
    /// About one story: summary, tags, stats.
    Details(i64),
    /// The AO3 account: log in, or who is logged in and Log out.
    Ao3,
}

/// In-app confirmation dialog (replaces the OS prompt so it matches the app).
pub struct Confirm {
    /// Deleting something: trash icon and a red button.
    pub danger: bool,
    pub title: SharedString,
    pub detail: SharedString,
    pub action: SharedString,
    pub on_yes: Box<dyn FnOnce(&mut Fander, &mut Context<Fander>)>,
}

pub struct Fander {
    pub(crate) lib: Arc<Mutex<Library>>,
    pub(crate) books: Vec<Entry>,
    pub(crate) prefs: Prefs,
    pub(crate) theme: Theme,
    pub(crate) page: Page,
    pub(crate) reader: Option<Reader>,
    pub(crate) speaker: Speaker,
    pub(crate) translator: Translator,
    pub(crate) search: Entity<TextInput>,
    pub(crate) download: DownloadState,
    pub(crate) find: FindState,
    pub(crate) settings: SettingsState,
    pub(crate) onboarding: OnboardingState,
    focus: FocusHandle,
    refocus: bool,
    /// (message, is_error, shown at, id that replays the arrival)
    toast: Option<(SharedString, widgets::Tone, Instant, usize)>,
    toasts_shown: usize,
    /// A newer release on GitHub: (version, page).
    update: Option<(String, String)>,
    /// Voice-model install progress (0..=100) while downloading.
    pub(crate) installing: Arc<Mutex<Option<u8>>>,
    /// Translation model being downloaded: (language, progress 0..=100).
    pub(crate) tr_installing: Arc<Mutex<Option<(&'static str, u8)>>>,
    /// Book being opened (title shown on the reader skeleton).
    pub(crate) opening: Option<String>,
    /// Downloads and updates, newest first (the Activity page).
    pub(crate) jobs: Vec<pages::activity::Job>,
    /// Library selection mode: the picked book ids (None when not selecting).
    pub(crate) selected: Option<Vec<i64>>,
    /// Library groups (opened from Lists).
    pub(crate) groups: Vec<fander_core::library::Group>,
    /// The Lists page: the open group or list, and AO3 actions asked this session.
    pub(crate) lists: pages::lists_page::ListsState,
    /// The group dialog (pick groups for stories, new group, rename), and its name box.
    pub(crate) group_dialog: Option<pages::groups::GroupDialog>,
    pub(crate) group_name: Entity<TextInput>,
    /// Search box of the group's "Add stories" dialog.
    pub(crate) group_search: Entity<TextInput>,
    /// A whole list downloading into its group, or the last one.
    pub(crate) list_job: Option<pages::lists::ListJob>,
    /// Library shows wide rows instead of the cover grid (remembered).
    pub(crate) library_list: bool,
    /// The Library's filters and order.
    pub(crate) shelf: pages::library::Shelf,
    pub(crate) confirm: Option<Confirm>,
    pub(crate) stats: pages::stats::StatsState,
    /// Rewind playing over everything (the yearly recap).
    pub(crate) rewind: Option<pages::stats::Rewind>,
    /// AO3 works the user left kudos on this session (source links).
    pub(crate) kudos_left: std::collections::HashSet<String>,
    /// AO3 works bookmarked this session (source links).
    pub(crate) bookmarked: std::collections::HashSet<String>,
    /// Comments of the AO3 story whose details are open.
    pub(crate) comments: Option<pages::comments::Comments>,
    /// The Library page's scroll position (for its back-to-top button).
    pub(crate) library_scroll: ScrollHandle,
    /// Scroll positions of the other scroll areas, by id, for their scrollbars (see `scroll`).
    scrolls: std::cell::RefCell<std::collections::HashMap<&'static str, (ScrollHandle, bool)>>,
    /// Wi-Fi sync server while Settings > Sync is on, and how many syncs it has seen.
    pub(crate) sync: Option<(fander_core::sync::Server, u32)>,
    /// Whether the OS is in dark mode (for the System theme).
    pub(crate) system_dark: bool,
    /// OS media controls (None if the system offers none).
    pub(crate) media: Option<media::Media>,
    /// Left button went down on our titlebar; the next mouse move starts a window drag.
    titlebar_drag: bool,
    _ticker: Task<()>,
    _appearance: Subscription,
}

impl Fander {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lib = Library::open_default().expect("cannot open library database");
        let prefs = Prefs::load(&lib);
        let system_dark = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        let theme = Theme::from_prefs(&prefs, system_dark);
        cx.set_global(theme);
        let appearance = cx.observe_window_appearance(window, |this: &mut Self, window, cx| {
            this.system_dark = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
            this.update_prefs(cx, |_| {});
        });
        let focus = cx.focus_handle();
        focus.focus(window);
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(120)).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        });
        let search = cx.new(|cx| TextInput::new("Search title, author, tag or fandom", cx).pill().leading(icon::SEARCH));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        let lib_list = lib.setting("library_view").as_deref() == Some("list");
        let shelf = pages::library::Shelf { sort: lib.setting("library_sort").unwrap_or_default(), ..Default::default() };
        let mut app = Self {
            page: if prefs.onboarded { Page::Library } else { Page::Onboarding },
            download: DownloadState::new(),
            find: FindState::new(&lib, cx),
            settings: SettingsState::new(&prefs, cx),
            onboarding: OnboardingState::new(cx),
            lib: Arc::new(Mutex::new(lib)),
            books: vec![],
            prefs,
            theme,
            reader: None,
            speaker: Speaker::new(),
            translator: Translator::new(),
            search,
            focus,
            refocus: false,
            toast: None,
            toasts_shown: 0,
            update: None,
            installing: Arc::default(),
            tr_installing: Arc::default(),
            opening: None,
            jobs: vec![],
            selected: None,
            groups: vec![],
            lists: Default::default(),
            group_dialog: None,
            group_name: cx.new(|cx| TextInput::new("Group name, e.g. Comfort reads", cx)),
            group_search: cx.new(|cx| TextInput::new("Search your stories", cx).leading(icon::SEARCH)),
            list_job: None,
            library_list: lib_list,
            shelf,
            confirm: None,
            sync: None,
            stats: Default::default(),
            rewind: None,
            kudos_left: Default::default(),
            comments: None,
            bookmarked: Default::default(),
            library_scroll: ScrollHandle::new(),
            scrolls: Default::default(),
            system_dark,
            media: media::Media::new(window),
            titlebar_drag: false,
            _ticker: ticker,
            _appearance: appearance,
        };
        app.refresh();
        cx.subscribe(&app.group_name, |this, _, _: &crate::input::Submit, cx| this.submit_group_name(cx)).detach();
        cx.observe(&app.group_search, |_, _, cx| cx.notify()).detach();
        // Look for a newer release now and every 12 hours while the app stays open.
        cx.spawn(async move |this, cx| {
            while this.update(cx, |this, cx| this.check_for_update(false, cx)).is_ok() {
                cx.background_executor().timer(Duration::from_secs(12 * 3600)).await;
            }
        })
        .detach();
        // Every January, last year's Rewind opens once (after onboarding).
        let due = app.lib.lock().unwrap().rewind_due();
        if app.prefs.onboarded
            && let Ok(Some(year)) = due
        {
            let _ = app.lib.lock().unwrap().mark_rewind_seen(year);
            app.open_rewind(year, cx);
        }
        // Dev-only: open a page directly (screenshots / UI work). e.g. FANDER_DEV_PAGE=reader
        #[cfg(debug_assertions)]
        if pages::lists_page::sample() {
            // FANDER_DEV_SAMPLE: invented stories in an empty (throwaway) library, and a pretend AO3 log-in.
            pages::lists_page::dev::seed(&app.lib.lock().unwrap());
            app.refresh();
        }
        #[cfg(debug_assertions)]
        if let Ok(page) = std::env::var("FANDER_DEV_PAGE") {
            match page.as_str() {
                p if p.starts_with("lists") => app.dev_lists_page(p, cx),
                "library" => app.page = Page::Library,
                "library-filters" => (app.page, app.shelf.open) = (Page::Library, true),
                "find" => app.page = Page::Find,
                "search" | "search-open" => app.dev_search(page == "search-open", cx),
                "search-tags" => app.dev_tags(cx),
                "find-filters" => app.dev_filters(cx),
                "find-link" => {
                    app.page = Page::Find;
                    app.find.words.update(cx, |i, cx| i.set_text("www.wattpad.com/story/81573543-text-me", cx));
                    app.submit_find(cx);
                }
                "settings" => app.page = Page::Settings,
                // settings-0 .. settings-5: one tab each.
                p if p.starts_with("settings-") => {
                    app.page = Page::Settings;
                    app.settings.tab = p[9..].parse().unwrap_or(0);
                }
                "details" => {
                    if let Some(id) = app.books.iter().find(|b| !b.meta.summary.is_empty()).or(app.books.first()).map(|b| b.id) {
                        app.page = Page::Details(id);
                    }
                }
                "activity" => app.page = Page::Activity,
                "ao3" => app.page = Page::Ao3,
                "author" => app.open_author(fander_core::source::SearchSite::Wattpad, "Mendokusai_xxx".into(), cx),
                "list" => app.open_list(fander_core::source::ListRef::Wattpad(1869525651), String::new(), String::new(), cx),
                "find-lists" => {
                    app.page = Page::Find;
                    app.find.words.update(cx, |i, cx| i.set_text("naruto", cx));
                    app.dev_lists(cx);
                }
                "group-dialog" => {
                    app.page = Page::Library;
                    let ids = app.books.iter().take(1).map(|b| b.id).collect();
                    app.open_group_dialog(pages::groups::GroupDialog::Pick(ids), cx);
                }
                "group-add" => {
                    if let Some(g) = app.groups.first().map(|g| g.id) {
                        app.open_group(Some(g), cx);
                        app.open_group_dialog(pages::groups::GroupDialog::Add(g), cx);
                    }
                }
                "library-top" => {
                    // Scrolled far down, so the back-to-top button shows.
                    app.page = Page::Library;
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_millis(800)).await;
                        this.update(cx, |this, cx| {
                            this.library_scroll.set_offset(point(px(0.), px(-100_000.)));
                            cx.notify();
                        })
                        .ok();
                    })
                    .detach();
                }
                "stats" => app.open_stats(None, cx),
                "rewind" => {
                    let y = app.lib.lock().unwrap().this_year().unwrap_or_default();
                    app.open_rewind(y, cx);
                    // FANDER_DEV_REWIND_AT=3: start on that card.
                    if let (Some(r), Some(at)) = (app.rewind.as_mut(), std::env::var("FANDER_DEV_REWIND_AT").ok().and_then(|v| v.parse::<usize>().ok())) {
                        r.at = at.min(r.slides.len() - 1);
                    }
                }
                "onboarding" => app.page = Page::Onboarding,
                "opening" => app.opening = Some("Harry Potter and the Methods of Rationality".into()),
                "lookup" => {
                    app.page = Page::Find;
                    app.download.lookup = pages::download::Lookup::Loading;
                }
                "reader" | "typography" | "voices" | "contents" | "translate" | "narrating" | "read-aloud" | "bookmark" => {
                    app.page = Page::Library;
                    if let Some(b) = app.books.first() {
                        let id = b.id;
                        app.open_book(id, cx);
                        let panel = match page.as_str() {
                            "typography" => Some(pages::reader::Panel::Typography),
                            "voices" => Some(pages::reader::Panel::Voices),
                            "contents" => Some(pages::reader::Panel::Contents),
                            "translate" => Some(pages::reader::Panel::Translate),
                            "read-aloud" => Some(pages::reader::Panel::ReadAloud),
                            "bookmark" => Some(pages::reader::Panel::Bookmark),
                            _ => None,
                        };
                        #[cfg(debug_assertions)]
                        if page == "narrating" || page == "read-aloud" {
                            cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(Duration::from_millis(900)).await;
                                this.update(cx, |this, cx| this.dev_fake_narration(cx)).ok();
                            })
                            .detach();
                        }
                        // FANDER_DEV_KEYS=right,right,left / FANDER_DEV_SCROLL=400x60: act on the open reader.
                        if let Ok(keys) = std::env::var("FANDER_DEV_KEYS") {
                            cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(Duration::from_millis(1500)).await;
                                for key in keys.split(',') {
                                    this.update(cx, |this, cx| this.on_key(key, cx)).ok();
                                    cx.background_executor().timer(Duration::from_millis(600)).await;
                                }
                            })
                            .detach();
                        }
                        if let Some((by, n)) = std::env::var("FANDER_DEV_SCROLL").ok().and_then(|v| {
                            let (by, n) = v.split_once('x')?;
                            Some((by.parse::<f32>().ok()?, n.parse::<u32>().ok()?))
                        }) {
                            // "400x60": 60 wheel steps of 400 px (the list only measures what it has drawn).
                            cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(Duration::from_millis(1500)).await;
                                for _ in 0..n {
                                    this.update(cx, |this, cx| this.dev_scroll(by, cx)).ok();
                                    cx.background_executor().timer(Duration::from_millis(40)).await;
                                }
                            })
                            .detach();
                        }
                        if let Some(panel) = panel {
                            cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(Duration::from_millis(800)).await;
                                this.update(cx, |this, cx| {
                                    if let Some(r) = this.reader.as_mut() {
                                        r.panel = panel;
                                    }
                                    cx.notify();
                                })
                                .ok();
                            })
                            .detach();
                        }
                    }
                }
                _ => {}
            }
        }
        app
    }

    /// Books and groups (deleting a book takes it out of its groups).
    pub(crate) fn refresh(&mut self) {
        let lib = self.lib.lock().unwrap();
        match lib.list().and_then(|b| Ok((b, lib.groups()?))) {
            Ok((b, g)) => (self.books, self.groups) = (b, g),
            Err(e) => self.toast = Some((format!("Library error: {e:#}").into(), widgets::Tone::Error, Instant::now(), 0)),
        }
    }

    pub(crate) fn notify_user(&mut self, msg: impl Into<SharedString>, tone: widgets::Tone, cx: &mut Context<Self>) {
        self.toasts_shown += 1;
        self.toast = Some((msg.into(), tone, Instant::now(), self.toasts_shown));
        cx.notify();
    }

    /// Changes preferences, saves them and re-themes the app.
    pub(crate) fn update_prefs(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Prefs)) {
        f(&mut self.prefs);
        self.prefs.save(&self.lib.lock().unwrap());
        self.theme = Theme::from_prefs(&self.prefs, self.system_dark);
        cx.set_global(self.theme);
        cx.notify();
    }

    pub(crate) fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.switch_stack(page);
        if matches!(page, Page::Details(_)) && !matches!(self.page, Page::Details(_)) {
            self.lists.details_from = if self.page == Page::Lists { Page::Lists } else { Page::Library };
        }
        self.page = page;
        self.selected = None;
        self.shelf.open = false;
        self.refocus = true;
        cx.notify();
    }

    pub(crate) fn ao3_cookie(&self) -> Option<String> {
        self.lib.lock().unwrap().setting("ao3_cookie").filter(|c| !c.is_empty())
    }

    /// Asks GitHub for a newer release. `manual` (Settings > About) always says what it found;
    /// the automatic checks only show the update pill.
    pub(crate) fn check_for_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async { fander_core::update::newer_release(env!("CARGO_PKG_VERSION")) }).await;
            this.update(cx, |this, cx| {
                match found {
                    Ok(Some(found)) => {
                        if manual {
                            this.notify_user(format!("Fander {} is out. Use the Update button at the top right.", found.0), Tone::Info, cx);
                        }
                        this.update = Some(found);
                    }
                    Ok(None) if manual => this.notify_user(format!("You have the latest version ({}).", env!("CARGO_PKG_VERSION")), Tone::Success, cx),
                    Err(e) if manual => this.notify_user(format!("Couldn't check for updates: {e:#}"), Tone::Error, cx),
                    _ => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Re-downloads a story already in the library, keeping the reading position.
    pub(crate) fn update_book(&mut self, url: String, title: String, cx: &mut Context<Self>) {
        self.start_download(url, title, None, cx);
    }

    pub(crate) fn import_files(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Import".into()),
        });
        let lib = self.lib.clone();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let count = paths.len();
            let errors = cx
                .background_executor()
                .spawn(async move {
                    paths
                        .iter()
                        .filter_map(|p| {
                            Incoming::from_file(p).and_then(|i| lib.lock().unwrap().add(i)).err().map(|e| {
                                format!("{}: {e:#}", p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            this.update(cx, |this, cx| {
                this.refresh();
                // Don't let a search, filter or scroll position hide what was just imported.
                if errors.len() < count {
                    this.search.update(cx, |i, cx| i.set_text("", cx));
                    this.shelf.picked.clear();
                    this.library_scroll.set_offset(point(px(0.), px(0.)));
                }
                match errors.is_empty() {
                    true => this.notify_user("Imported.", Tone::Success, cx),
                    false => this.notify_user(errors.join("; "), Tone::Error, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Asks in an in-app dialog; `on_yes` runs only if the user confirms.
    pub(crate) fn ask(
        &mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        action: impl Into<SharedString>,
        on_yes: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.confirm = Some(Confirm { danger: true, title: title.into(), detail: detail.into(), action: action.into(), on_yes: Box::new(on_yes) });
        cx.notify();
    }

    /// Like `ask`, for a question that deletes nothing (no trash icon, no red button).
    pub(crate) fn ask_plain(
        &mut self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        action: impl Into<SharedString>,
        on_yes: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.confirm = Some(Confirm { danger: false, title: title.into(), detail: detail.into(), action: action.into(), on_yes: Box::new(on_yes) });
        cx.notify();
    }

    fn answer(&mut self, yes: bool, cx: &mut Context<Self>) {
        if let Some(c) = self.confirm.take() {
            if yes {
                (c.on_yes)(self, cx);
            }
        }
        cx.notify();
    }

    /// Deletes books after asking once (one or many).
    pub(crate) fn delete_books(&mut self, ids: Vec<i64>, cx: &mut Context<Self>) {
        let title = match ids.as_slice() {
            [] => return,
            [id] => {
                let name = self.books.iter().find(|b| b.id == *id).map(|b| b.meta.title.clone()).unwrap_or_default();
                format!("Delete \"{name}\"?")
            }
            ids => format!("Delete {} stories?", ids.len()),
        };
        let detail = if ids.len() == 1 { "The book file is removed from this computer." } else { "The book files are removed from this computer." };
        self.ask(title, detail, "Delete", move |this, cx| {
            let errors: Vec<String> = ids.iter().filter_map(|id| this.lib.lock().unwrap().remove(*id).err().map(|e| format!("{e:#}"))).collect();
            if !errors.is_empty() {
                this.notify_user(format!("Delete failed: {}", errors.join("; ")), Tone::Error, cx);
            }
            this.selected = None;
            this.refresh();
            if matches!(this.page, Page::Details(_)) {
                this.go(this.lists.details_from, cx);
            }
        }, cx);
    }

    /// Starts the one-time voice-model download in the background.
    pub(crate) fn install_model(&mut self, cx: &mut Context<Self>) {
        self.with_model(cx, |_, _| {});
    }

    /// Ensures the voice model exists (downloading it once), then runs `then`.
    pub(crate) fn with_model(&mut self, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) {
        if tts::model_installed() {
            return then(self, cx);
        }
        if self.installing.lock().unwrap().is_some() {
            return self.notify_user("The voice is still downloading…", Tone::Warn, cx);
        }
        *self.installing.lock().unwrap() = Some(0);
        let progress = self.installing.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let p = progress.clone();
                    let r = tts::install_model(move |done, total| {
                        if total > 0 {
                            *p.lock().unwrap() = Some((done * 100 / total) as u8);
                        }
                    });
                    *progress.lock().unwrap() = None;
                    r
                })
                .await;
            this.update(cx, |this, cx| match res {
                Ok(()) => {
                    this.notify_user("Offline voice installed.", Tone::Success, cx);
                    this.speaker.warm_up(this.prefs.voice);
                    then(this, cx);
                }
                Err(e) => this.notify_user(format!("Voice download failed: {e:#}"), Tone::Error, cx),
            })
            .ok();
        })
        .detach();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.installing.lock().unwrap().is_some() || self.tr_installing.lock().unwrap().is_some() {
            cx.notify();
        }
        if self.toast.as_ref().is_some_and(|(_, err, at, _)| at.elapsed() > Duration::from_secs(if matches!(err, widgets::Tone::Error | widgets::Tone::Warn) { 8 } else { 4 })) {
            self.toast = None;
            cx.notify();
        }
        self.tick_reader(cx);
        self.tick_media(cx);
        self.tick_sync(cx);
    }

    /// The drawer; `rail` (narrow windows) keeps only the icons.
    fn render_sidebar(&mut self, rail: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let installing = *self.installing.lock().unwrap();
        let installed = tts::model_installed();
        let running = self.jobs.iter().filter(|j| j.running()).count();
        let greeting = if self.prefs.name.is_empty() { "Welcome back".to_string() } else { format!("Hi, {}", self.prefs.name) };
        let nav = |id, ic, ic_sel, label: &'static str, page: Page, this: &Self, cx: &mut Context<Self>| {
            let details = matches!(this.page, Page::Details(_)) && this.lists.details_from == page;
            let selected = this.page == page || details || (page == Page::Settings && this.page == Page::Ao3);
            let item = if rail {
                nav_item(id, ic, ic_sel, "", selected, &t).w(px(56.)).px_0().gap_0().justify_center().tooltip(move |_, cx| cx.new(|_| pages::library::Tip(label)).into())
            } else {
                nav_item(id, ic, ic_sel, label, selected, &t)
            };
            item.on_click(cx.listener(move |this, _, _, cx| if page == Page::Stats { this.open_stats(None, cx) } else { this.go(page, cx) }))
        };

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(if rail { 80. } else { 256. }))
            .h_full()
            .px_3()
            .py_6()
            .bg(t.surface)
            .when(rail, |d| d.items_center())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .when(!rail, |d| d.px_4())
                    .child(icon(icon::MARK, 30., t.primary))
                    .when(!rail, |d| d.child(div().font_family(t.head_font()).text_size(px(22.)).font_weight(FontWeight::BOLD).child("Fander"))),
            )
            .map(|d| if rail { d.child(div().mb_8()) } else { d.child(div().px_4().mt_1().mb_8().text_size(px(13.)).text_color(t.muted).child(greeting)) })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(nav("nav-lib", icon::LIBRARY, icon::LIBRARY_FILL, "Library", Page::Library, self, cx))
                    .child(nav("nav-find", icon::SEARCH, icon::SEARCH, "Find stories", Page::Find, self, cx))
                    .child(nav("nav-lists", icon::LISTS, icon::LISTS_FILL, "Lists", Page::Lists, self, cx))
                    .child(nav("nav-act", icon::ACTIVITY, icon::ACTIVITY, "Activity", Page::Activity, self, cx).when(running > 0, |d| {
                        if rail {
                            d.relative().child(div().absolute().top_1().right_1().child(badge(running.to_string(), t.primary, t.on_primary, &t)))
                        } else {
                            d.child(div().flex_1()).child(badge(running.to_string(), t.primary, t.on_primary, &t))
                        }
                    }))
                    .child(nav("nav-stats", icon::SPARKLE, icon::SPARKLE, "Your reading", Page::Stats, self, cx))
                    .child(nav("nav-set", icon::SETTINGS, icon::SETTINGS_FILL, "Settings", Page::Settings, self, cx)),
            )
            .child(div().flex_1())
            .when(!installed && self.prefs.read_aloud && !rail, |d| {
                d.child(
                    div()
                        .mx_1()
                        .p_4()
                        .rounded(t.r(16.))
                        .bg(t.tertiary_container)
                        .text_color(t.on_tertiary_container)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(icon(icon::HEADPHONES, 18., t.on_tertiary_container))
                                .child(div().text_size(px(14.)).font_weight(FontWeight::BOLD).child("Offline voices")),
                        )
                        .map(|d| match installing {
                            Some(pct) => d
                                .child(div().text_size(px(12.)).child(format!("Downloading… {pct}%")))
                                .child(progress_bar(pct as f32 / 100., t.on_tertiary_container, theme::alpha(t.on_tertiary_container, 0.18), 4.)),
                            None => d.child(div().text_size(px(12.)).child("For read-aloud. A 130 MB download, once.")).child(
                                div().flex().child(
                                    text_button("sb-voice", Some(icon::DOWNLOAD), "Download", &t)
                                        .ml(px(-12.))
                                        .text_color(t.on_tertiary_container)
                                        .on_click(cx.listener(|this, _, _, cx| this.install_model(cx))),
                                ),
                            ),
                        }),
                )
            })
    }

    /// The confirmation dialog, styled like the app's other dialogs.
    fn render_confirm(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let c = self.confirm.as_ref()?;
        let t = self.theme;
        let danger_hover = theme::mix(t.danger_container, t.on_danger_container, 0.08);
        let rise = if t.reduce_motion { 0. } else { 12. };
        Some(
            div()
                .id("confirm-scrim")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(alpha(t.bg, 0.6))
                .occlude()
                .on_click(cx.listener(|this, _, _, cx| this.answer(false, cx)))
                .child(
                    div()
                        .id("confirm")
                        .w(px(420.))
                        .p_6()
                        .rounded(t.r(28.))
                        .bg(t.surface_hi)
                        .raised(&t)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .when(c.danger, |d| d.child(icon(icon::TRASH, 24., t.on_danger_container)))
                        .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).line_clamp(3).child(c.title.clone()))
                        .child(div().text_size(px(14.)).text_color(t.muted).child(c.detail.clone()))
                        .child(
                            div()
                                .mt_3()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(text_button("confirm-no", None, "Cancel", &t).on_click(cx.listener(|this, _, _, cx| this.answer(false, cx))))
                                .child(
                                    filled_button("confirm-yes", None, c.action.clone(), &t)
                                        .when(c.danger, |b| b.bg(t.danger_container).text_color(t.on_danger_container).hover(move |s| s.bg(danger_hover)))
                                        .on_click(cx.listener(|this, _, _, cx| this.answer(true, cx))),
                                ),
                        )
                        .with_animation("confirm-in", Animation::new(Duration::from_millis(220)).with_easing(ease_out), move |d, p| {
                            d.opacity(p).relative().top(px(rise * (1. - p)))
                        }),
                ),
        )
    }

    /// Top-right pill when GitHub has a newer release; a click opens its page and hides it.
    /// Not over an open book: it would cover the reader's buttons.
    fn render_update(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (version, url) = self.update.clone().filter(|_| self.reader.is_none())?;
        let t = self.theme;
        Some(
            div().absolute().top(px(48.)).right(px(16.)).child(
                div()
                    .id("update")
                    .cursor_pointer()
                    .px_4()
                    .py_2()
                    .rounded(t.ctl())
                    .bg(t.primary)
                    .text_color(t.on_primary)
                    .text_size(px(13.))
                    .raised(&t)
                    .child(format!("Fander {version} is out. Update"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.open_url(&url);
                        this.update = None;
                        cx.notify();
                    })),
            ),
        )
    }

    fn render_toast(&self) -> Option<impl IntoElement> {
        let (msg, tone, _, n) = self.toast.clone()?;
        let t = self.theme;
        // Info on the inverse surface, like a Material snackbar; the rest in their tone's color.
        let (bg, fg, ic) = tone.colors(&t);
        Some(
            div().absolute().bottom(px(24.)).left_0().right_0().flex().justify_center().child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .max_w(px(640.))
                    .px_5()
                    .py_3()
                    .rounded(t.r(12.))
                    .bg(bg)
                    .text_color(fg)
                    .raised(&t)
                    .text_size(px(14.))
                    .child(icon(ic, 18., fg))
                    .child(msg)
                    .with_animation(("toast", n), Animation::new(Duration::from_millis(260)).with_easing(ease_out), {
                        let rise = if t.reduce_motion { 0. } else { 16. };
                        move |d, p| d.opacity(p).relative().top(px(rise * (1. - p)))
                    }),
            ),
        )
    }
}

impl Render for Fander {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.refocus) {
            self.focus.focus(window);
        }
        // Scroll areas not drawn last frame start at the top again, as gpui's own do.
        self.scrolls.get_mut().retain(|_, (_, drawn)| std::mem::take(drawn));
        let t = self.theme;
        let body = if self.reader.is_some() {
            self.render_reader(window.viewport_size().width >= px(1000.), window, cx).into_any_element()
        } else if let Some(title) = self.opening.clone() {
            self.render_reader_skeleton(&title, cx).into_any_element()
        } else if self.page == Page::Onboarding {
            self.render_onboarding(cx).into_any_element()
        } else {
            let page = match self.page {
                Page::Find => self.render_find(cx).into_any_element(),
                Page::Lists => self.render_lists(cx),
                Page::Activity => self.render_activity(cx).into_any_element(),
                Page::Settings => self.render_settings(cx).into_any_element(),
                Page::Stats => self.render_stats(cx).into_any_element(),
                Page::Details(id) => self.render_details(id, cx).into_any_element(),
                Page::Ao3 => self.render_ao3(cx).into_any_element(),
                _ => self.render_library(cx).into_any_element(),
            };
            let key: ElementId = match self.page {
                Page::Find => "page-find".into(),
                Page::Lists => "page-lists".into(),
                Page::Activity => "page-act".into(),
                Page::Settings => "page-set".into(),
                Page::Stats => ("page-stats", self.stats.year as usize).into(),
                Page::Details(id) => ("page-info", id as usize).into(),
                Page::Ao3 => "page-ao3".into(),
                _ => "page-lib".into(),
            };
            div()
                .flex()
                .size_full()
                // Below this the drawer would squeeze the page; keep only its icons.
                .child(self.render_sidebar(window.viewport_size().width < px(1000.), cx))
                .child(div().flex_1().min_w_0().h_full().child(arrive(div().size_full().child(page), key, &t)))
                .into_any_element()
        };
        // GNOME (Wayland) draws no titlebar for us, so we draw one plus resize edges.
        let csd = match window.window_decorations() {
            Decorations::Client { tiling } => Some(tiling),
            Decorations::Server => None,
        };
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| match e.keystroke.key.as_str() {
                "escape" if this.rewind.is_some() => {
                    this.rewind = None;
                    cx.notify();
                }
                "right" | "space" | "enter" if this.rewind.is_some() => this.rewind_step(1, cx),
                "left" if this.rewind.is_some() => this.rewind_step(-1, cx),
                _ if this.rewind.is_some() => {}
                "escape" if this.confirm.is_some() => this.answer(false, cx),
                "enter" if this.confirm.is_some() => this.answer(true, cx),
                _ if this.confirm.is_some() => {}
                "escape" if this.selected.is_some() && this.reader.is_none() => {
                    this.selected = None;
                    cx.notify();
                }
                key => this.on_key(key, cx),
            }))
            .relative()
            .size_full()
            .bg(t.bg)
            .text_color(t.text)
            .font_family(t.ui_font())
            .flex()
            .flex_col()
            .children(csd.map(|_| self.render_titlebar(window, cx)))
            .child(div().flex_1().min_h_0().w_full().child(body))
            .children(self.render_update(cx))
            .children(self.render_rewind(window, cx))
            .children(self.render_confirm(cx))
            .children(self.render_group_dialog(cx))
            .children(self.render_toast())
            .when(csd.is_some_and(|tiling| !tiling.is_tiled()), |d| d.children(resize_edges()))
    }
}

impl Fander {
    /// The scroll position of scroll area `id`, kept while it shows, so its scrollbar can read it.
    pub(crate) fn scroll(&self, id: &'static str) -> ScrollHandle {
        let mut all = self.scrolls.borrow_mut();
        let (handle, drawn) = all.entry(id).or_insert_with(|| (ScrollHandle::new(), true));
        *drawn = true;
        handle.clone()
    }

    /// Drag area plus minimize / maximize / close, for client-side decorations only.
    fn render_titlebar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let controls = window.window_controls();
        let button = |id: &'static str, ic: &'static str, label: &'static str| {
            let hover = alpha(t.text, 0.14);
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(26.))
                .rounded(t.full())
                .cursor_pointer()
                .bg(alpha(t.text, 0.07))
                .hover(move |s| s.bg(hover))
                .tooltip(move |_, cx| cx.new(|_| pages::library::Tip(label)).into())
                .child(icon(ic, 13., t.text))
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            .h(px(38.))
            .pr(px(8.))
            .gap(px(12.))
            .bg(t.bg)
            .child(
                div()
                    .id("titlebar-drag")
                    .flex_1()
                    .h_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, window, _| {
                            if e.click_count == 2 {
                                this.titlebar_drag = false;
                                window.zoom_window();
                            } else {
                                this.titlebar_drag = true;
                            }
                        }),
                    )
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.titlebar_drag = false))
                    .on_mouse_move(cx.listener(|this, _, window, _| {
                        if std::mem::take(&mut this.titlebar_drag) {
                            window.start_window_move();
                        }
                    }))
                    .on_mouse_down(MouseButton::Right, |e, window, _| window.show_window_menu(e.position)),
            )
            .when(controls.minimize, |d| {
                d.child(button("win-min", icon::MINUS, "Minimize").on_click(|_, window, _| window.minimize_window()))
            })
            .when(controls.maximize, |d| {
                d.child(button("win-max", icon::MAXIMIZE, "Maximize").on_click(|_, window, _| window.zoom_window()))
            })
            .child(button("win-close", icon::CLOSE, "Close").on_click(|_, window, _| window.remove_window()))
    }
}

/// Invisible strips along the window border that start a compositor resize.
fn resize_edges() -> Vec<AnyElement> {
    const E: f32 = 6.;
    let strip = |edge: ResizeEdge, cursor: CursorStyle| {
        div()
            .absolute()
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.start_window_resize(edge);
            })
    };
    use CursorStyle::*;
    vec![
        strip(ResizeEdge::Top, ResizeUpDown).top_0().left_0().w_full().h(px(E)),
        strip(ResizeEdge::Bottom, ResizeUpDown).bottom_0().left_0().w_full().h(px(E)),
        strip(ResizeEdge::Left, ResizeLeftRight).top_0().left_0().h_full().w(px(E)),
        strip(ResizeEdge::Right, ResizeLeftRight).top_0().right_0().h_full().w(px(E)),
        strip(ResizeEdge::TopLeft, ResizeUpLeftDownRight).top_0().left_0().size(px(E * 2.)),
        strip(ResizeEdge::BottomRight, ResizeUpLeftDownRight).bottom_0().right_0().size(px(E * 2.)),
        strip(ResizeEdge::TopRight, ResizeUpRightDownLeft).top_0().right_0().size(px(E * 2.)),
        strip(ResizeEdge::BottomLeft, ResizeUpRightDownLeft).bottom_0().left_0().size(px(E * 2.)),
    ]
    .into_iter()
    .map(IntoElement::into_any_element)
    .collect()
}

actions!(fander, [Quit]);

fn main() {
    fander_core::translate::init_threads();
    Application::new().with_assets(assets::Assets).with_http_client(std::sync::Arc::new(assets::CoverClient)).run(|cx: &mut App| {
        assets::load_fonts(cx);
        input::bind_keys(cx);
        // macOS app menu (Cmd+Q); other platforms ignore menus.
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![Menu { name: "Fander".into(), items: vec![MenuItem::action("Quit Fander", Quit)] }]);
        #[cfg(target_os = "macos")]
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
        #[allow(unused_mut)]
        let mut start = size(px(1240.), px(840.));
        // Dev-only: FANDER_DEV_SIZE=860x600 opens at that size (small-window screenshots).
        #[cfg(debug_assertions)]
        if let Some((w, h)) = std::env::var("FANDER_DEV_SIZE").ok().and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
        }) {
            start = size(px(w), px(h));
        }
        let bounds = Bounds::centered(None, start, cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.), px(600.))),
                titlebar: Some(TitlebarOptions { title: Some("Fander".into()), ..Default::default() }),
                app_id: Some("fander".into()),
                // gpui asks for server decorations by default; GNOME never answers that, so the window had no titlebar at all.
                window_decorations: cfg!(target_os = "linux").then_some(WindowDecorations::Client),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Fander::new(window, cx)),
        )
        .expect("failed to open window");
        cx.on_window_closed(|cx| cx.quit()).detach();
        cx.activate(true);
    });
}
