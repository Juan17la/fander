//! Settings: profile, appearance, reading, languages, read-aloud model, sources, storage, about;
//! and the AO3 account page.

use crate::Fander;
use crate::assets::icon;
use crate::input::{Submit, TextInput};
use crate::theme::{AppTheme, LOOKS, Looks, Prefs, Theme, alpha, parse_hex, swatches};
use crate::widgets::*;
use fander_core::tts;
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::rc::Rc;

pub struct SettingsState {
    pub name: Entity<TextInput>,
    pub cookie: Entity<TextInput>,
    /// AO3 log-in: the password is sent once and cleared, never kept.
    pub ao3_login: Entity<TextInput>,
    pub ao3_password: Entity<TextInput>,
    pub logging_in: bool,
    /// Why the last log-in failed, shown in the form.
    pub ao3_error: Option<String>,
    /// "Trouble logging in?" unfolded (the session-cookie box).
    pub ao3_trouble: bool,
    /// Where the AO3 page goes back to (Settings or Find).
    pub ao3_back: crate::Page,
    /// The open Settings tab (General, Reading, Read aloud, Accounts, Sync & storage, About).
    pub tab: usize,
    pub primary_hex: Entity<TextInput>,
    pub secondary_hex: Entity<TextInput>,
}

impl SettingsState {
    pub fn new(prefs: &Prefs, cx: &mut Context<Fander>) -> Self {
        let mk = |ph: &str, text: String, cx: &mut Context<Fander>| {
            cx.new(|cx| {
                let mut i = TextInput::new(ph, cx);
                i.set_text(text, cx);
                i
            })
        };
        let name = mk("Your name", prefs.name.clone(), cx);
        // Write-only: it never shows the kept session.
        let cookie = cx.new(|cx| TextInput::new("_otwarchive_session value", cx).masked());
        let ao3_login = mk("User name or email", String::new(), cx);
        let ao3_password = cx.new(|cx| TextInput::new("Password", cx).masked());
        cx.subscribe(&ao3_password, |this, _, _: &Submit, cx| this.log_in_ao3(cx)).detach();
        let primary_hex = mk("#RRGGBB", format!("#{:06X}", prefs.primary), cx);
        let secondary_hex = mk("#RRGGBB", format!("#{:06X}", prefs.secondary), cx);
        cx.subscribe(&name, |this, _, _: &Submit, cx| this.save_name(cx)).detach();
        cx.subscribe(&cookie, |this, _, _: &Submit, cx| this.save_cookie(cx)).detach();
        cx.subscribe(&primary_hex, |this, _, _: &Submit, cx| this.apply_hex(true, cx)).detach();
        cx.subscribe(&secondary_hex, |this, _, _: &Submit, cx| this.apply_hex(false, cx)).detach();
        Self { name, cookie, ao3_login, ao3_password, logging_in: false, ao3_error: None, ao3_trouble: false, ao3_back: crate::Page::Settings, tab: 0, primary_hex, secondary_hex }
    }

    /// Keeps the hex boxes in step when a swatch is picked.
    pub fn sync_colors(&self, prefs: &Prefs, cx: &mut App) {
        self.primary_hex.update(cx, |i, cx| i.set_text(format!("#{:06X}", prefs.primary), cx));
        self.secondary_hex.update(cx, |i, cx| i.set_text(format!("#{:06X}", prefs.secondary), cx));
    }
}

impl Fander {
    fn save_name(&mut self, cx: &mut Context<Self>) {
        let name = self.settings.name.read(cx).text().trim().to_string();
        self.update_prefs(cx, |p| p.name = name);
        self.notify_user("Name saved.", Tone::Success, cx);
    }

    /// Opens the AO3 account page; it comes back here after a log-in.
    pub(crate) fn open_ao3(&mut self, cx: &mut Context<Self>) {
        self.settings.ao3_back = if self.page == crate::Page::Ao3 { crate::Page::Settings } else { self.page };
        self.settings.ao3_error = None;
        self.go(crate::Page::Ao3, cx);
    }

    fn save_cookie(&mut self, cx: &mut Context<Self>) {
        let text = self.settings.cookie.read(cx).text();
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        // Accept a bare value or a full "name=value" cookie string.
        let cookie = if text.contains('=') { text.to_string() } else { format!("_otwarchive_session={text}") };
        {
            let lib = self.lib.lock().unwrap();
            let _ = lib.set_setting("ao3_cookie", &cookie);
            // A pasted session belongs to no name Fander knows.
            let _ = lib.set_setting("ao3_user", "");
        }
        self.forget_ao3_account();
        self.settings.cookie.update(cx, |i, cx| i.set_text("", cx));
        self.notify_user("AO3 session saved.", Tone::Success, cx);
        self.go(self.settings.ao3_back, cx);
    }

    pub(crate) fn log_in_ao3(&mut self, cx: &mut Context<Self>) {
        let login = self.settings.ao3_login.read(cx).text();
        let password = self.settings.ao3_password.read(cx).text();
        if login.trim().is_empty() || password.is_empty() {
            self.settings.ao3_error = Some("Type your AO3 user name and password.".into());
            return cx.notify();
        }
        if self.settings.logging_in {
            return;
        }
        self.settings.logging_in = true;
        self.settings.ao3_error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { fander_core::source::ao3_login(&login, &password) }).await;
            this.update(cx, |this, cx| {
                this.settings.logging_in = false;
                match res {
                    Ok((user, cookie)) => {
                        {
                            let lib = this.lib.lock().unwrap();
                            let _ = lib.set_setting("ao3_cookie", &cookie);
                            let _ = lib.set_setting("ao3_user", &user);
                        }
                        this.forget_ao3_account();
                        this.settings.ao3_password.update(cx, |i, cx| i.set_text("", cx));
                        this.notify_user(&format!("Logged in to AO3 as {user}."), Tone::Success, cx);
                        this.go(this.settings.ao3_back, cx);
                    }
                    // In the form, where the user is looking.
                    Err(e) => this.settings.ao3_error = Some(format!("{e:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Forgets the AO3 session on this computer.
    fn log_out_ao3(&mut self, cx: &mut Context<Self>) {
        {
            let lib = self.lib.lock().unwrap();
            let _ = lib.set_setting("ao3_cookie", "");
            let _ = lib.set_setting("ao3_user", "");
        }
        self.forget_ao3_account();
        self.notify_user("Logged out of AO3.", Tone::Success, cx);
    }

    fn apply_hex(&mut self, primary: bool, cx: &mut Context<Self>) {
        let input = if primary { &self.settings.primary_hex } else { &self.settings.secondary_hex };
        match parse_hex(&input.read(cx).text()) {
            Some(hex) => self.update_prefs(cx, |p| if primary { p.primary = hex } else { p.secondary = hex }),
            None => self.notify_user("Use a color like #5E5CE6.", Tone::Warn, cx),
        }
    }

    fn remove_model(&mut self, cx: &mut Context<Self>) {
        self.ask(
            "Remove the offline voices?",
            "Frees about 180 MB. Read-aloud will download them again the next time you use it.",
            "Remove",
            |this, cx| {
                this.speaker.stop();
                match tts::remove_model() {
                    Ok(()) => this.notify_user("Voices removed.", Tone::Success, cx),
                    Err(e) => this.notify_user(format!("Could not remove voices: {e:#}"), Tone::Error, cx),
                }
            },
            cx,
        );
    }

    /// The looks as small previews, each drawn in its own shapes, type and colors.
    pub(crate) fn look_picker(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div().grid().grid_cols(3).gap_3().children(LOOKS.iter().map(|&(look, key, label, ..)| {
            let selected = self.prefs.look == look;
            let mut p = self.prefs.clone();
            p.set_look(look);
            let l = Theme::from_prefs(&p, self.system_dark);
            div()
                .id(SharedString::from(format!("look-{key}")))
                .flex()
                .flex_col()
                .gap_2()
                .p_1()
                .rounded(t.r(16.))
                .border_2()
                .border_color(if selected { t.primary } else { gpui::transparent_black() })
                .cursor_pointer()
                .hover(|s| s.bg(alpha(t.text, 0.06)))
                .child(
                    div().p_3().rounded(t.r(12.)).border_1().border_color(t.border).bg(l.bg).text_color(l.text).font_family(l.ui_font()).child(
                        card(&l)
                            .p_3()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().font_family(l.title_font()).text_size(px(17.)).font_weight(FontWeight::BOLD).truncate().child("Once upon a time"))
                            .child(div().text_size(px(12.)).text_color(l.muted).child("Chapter 3 of 12"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().px_3().py_1().rounded(l.ctl()).outlined(&l).bg(l.primary).text_color(l.on_primary).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child("Read"))
                                    .child(badge("New", l.secondary_container, l.on_secondary_container, &l)),
                            ),
                    ),
                )
                .child(
                    div()
                        .pb_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(selected, |d| d.child(icon(icon::CHECK, 14., t.primary)))
                        .child(label),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.prefs.look != look {
                        this.update_prefs(cx, |p| p.set_look(look));
                        this.settings.sync_colors(&this.prefs, cx);
                    }
                }))
        }))
    }

    pub(crate) fn render_settings(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let voices = self.scroll("set-voices");
        let p = self.prefs.clone();
        let weak = cx.entity().downgrade();
        let handler = |f: fn(&mut Prefs)| -> Handler {
            let weak = weak.clone();
            Rc::new(move |_, cx| {
                weak.update(cx, |this, cx| this.update_prefs(cx, f)).ok();
            })
        };
        // No title for a tab's only section: the tab already names it.
        let section = |title: Option<&'static str>, ic: &'static str, rows: Vec<AnyElement>| {
            let mut body = card(&t).flex().flex_col();
            for (i, row) in rows.into_iter().enumerate() {
                if i > 0 {
                    body = body.child(divider(&t));
                }
                body = body.child(row);
            }
            div()
                .flex()
                .flex_col()
                .gap_3()
                .when_some(title, |d, title| d.child(div().flex().items_center().gap_2().px_2().child(icon(ic, 20., t.primary)).child(section_heading(title, &t))))
                .child(body)
        };
        let swatch_row = |primary: bool, cx: &mut Context<Self>| {
            let current = if primary { p.primary } else { p.secondary };
            let input = if primary { self.settings.primary_hex.clone() } else { self.settings.secondary_hex.clone() };
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().flex().flex_wrap().gap_2().children(swatches(p.look).iter().map(|(hex, _)| {
                    let hex = *hex;
                    swatch(SharedString::from(format!("set-sw-{primary}-{hex:06X}")), rgb(hex).into(), current == hex, &t).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.update_prefs(cx, |p| if primary { p.primary = hex } else { p.secondary = hex });
                            this.settings.sync_colors(&this.prefs, cx);
                        },
                    ))
                })))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(140.)).child(input))
                        .child(tonal_button(SharedString::from(format!("hex-{primary}")), None, "Apply", &t).on_click(cx.listener(move |this, _, _, cx| this.apply_hex(primary, cx)))),
                )
        };

        let installed = tts::model_installed();
        let installing = *self.installing.lock().unwrap();
        let model_status = match (installed, installing) {
            (true, _) => format!("Kokoro-82M · installed · {} MB", tts::model_size() / 1_000_000),
            (false, Some(pct)) => format!("Downloading… {pct}%"),
            (false, None) => "Not installed · ~130 MB download".into(),
        };
        let weak2 = cx.entity().downgrade();
        let speed_set: Rc<dyn Fn(f32, &mut Window, &mut App)> = Rc::new(move |v, _, cx| {
            weak2.update(cx, |this, cx| this.set_speed(v, cx)).ok();
        });
        let books_dir = self.lib.lock().unwrap().books_dir().to_path_buf();

        // One tab per area (General, Reading, Read aloud, Accounts, Sync & storage, About).
        let tab = self.settings.tab;
        let sections: Vec<AnyElement> = match tab {
            0 => vec![
                section(
                    Some("Profile"),
                    icon::USER,
                    vec![setting_row(
                        "Name",
                        Some("Used to greet you."),
                        div()
                            .flex()
                            .gap_2()
                            .child(div().w(px(220.)).child(self.settings.name.clone()))
                            .child(tonal_button("save-name", None, "Save", &t).on_click(cx.listener(|this, _, _, cx| this.save_name(cx)))),
                        &t,
                    )
                    .into_any_element()],
                )
                .into_any_element(),
                section(
                    Some("Appearance"),
                    icon::PALETTE,
                    vec![
                        div()
                            .px_6()
                            .py_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child("Style"))
                                    .child(div().mt_1().text_size(px(13.)).text_color(t.muted).child("Shapes, type and colors. Each style has its own colors and remembers the ones you pick for it.")),
                            )
                            .child(self.look_picker(&t, cx))
                            .into_any_element(),
                        setting_row(
                            "Theme",
                            Some("System follows your computer's light or dark mode."),
                            segmented(
                                "set-theme",
                                vec![
                                    ("System".into(), p.app_theme == AppTheme::System, handler(|p| p.app_theme = AppTheme::System)),
                                    ("Light".into(), p.app_theme == AppTheme::Light, handler(|p| p.app_theme = AppTheme::Light)),
                                    ("Dark".into(), p.app_theme == AppTheme::Dark, handler(|p| p.app_theme = AppTheme::Dark)),
                                ],
                                &t,
                            ),
                            &t,
                        )
                        .into_any_element(),
                        div().px_6().py_4().flex().flex_col().gap_3().child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child("Primary color")).child(swatch_row(true, cx)).into_any_element(),
                        div().px_6().py_4().flex().flex_col().gap_3().child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child("Secondary color")).child(swatch_row(false, cx)).into_any_element(),
                        setting_row(
                            "Reduce motion",
                            Some("Keeps fades and loading indicators, removes sliding and bouncing."),
                            switch("reduce-motion", p.reduce_motion, &t).on_click(cx.listener(|this, _, _, cx| this.update_prefs(cx, |p| p.reduce_motion = !p.reduce_motion))),
                            &t,
                        )
                        .into_any_element(),
                    ],
                )
                .into_any_element(),
            ],
            1 => vec![
                section(Some("Reading"), icon::TYPE, vec![self.typography(&t, cx).into_any_element()])
                .into_any_element(),
                section(Some("Languages"), icon::TRANSLATE, self.language_rows(&t, cx))
                .into_any_element(),
            ],
            2 => vec![
                section(
                    None,
                    icon::WAVE,
                    std::iter::once(
                        setting_row(
                            "Read aloud",
                            Some("Show the play button, voices and speed. Off keeps the reader to just reading."),
                            switch("read-aloud", p.read_aloud, &t).on_click(cx.listener(|this, _, _, cx| this.set_read_aloud(!this.prefs.read_aloud, cx))),
                            &t,
                        )
                        .into_any_element(),
                    )
                    .chain(p.read_aloud.then(|| vec![
                        setting_row(
                            "Offline voices",
                            Some(&model_status),
                            match (installed, installing) {
                                (true, _) => tonal_button("rm-model", Some(icon::TRASH), "Remove", &t)
                                    .on_click(cx.listener(|this, _, _, cx| this.remove_model(cx)))
                                    .into_any_element(),
                                (false, Some(pct)) => div().w(px(160.)).child(progress_bar(pct as f32 / 100., t.primary, t.surface_hi, 6.)).into_any_element(),
                                (false, None) => filled_button("get-model", Some(icon::DOWNLOAD), "Download", &t)
                                    .on_click(cx.listener(|this, _, _, cx| this.install_model(cx)))
                                    .into_any_element(),
                            },
                            &t,
                        )
                        .into_any_element(),
                        setting_row(
                            "Speed",
                            Some(&format!("{:.2}×", p.speed)),
                            slider("set-speed", p.speed, 0.5..2.0, 0.05, 240., &t, speed_set),
                            &t,
                        )
                        .into_any_element(),
                        setting_row(
                            "Continue to the next chapter",
                            Some("Keep reading aloud when a chapter ends."),
                            switch("auto-cont", p.auto_continue, &t).on_click(cx.listener(|this, _, _, cx| this.update_prefs(cx, |p| p.auto_continue = !p.auto_continue))),
                            &t,
                        )
                        .into_any_element(),
                        div()
                            .flex()
                            .flex_col()
                            .child(div().px_6().pt_4().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child("Voice"))
                            .child(div().id("set-voices").h(px(360.)).overflow_y_scroll().track_scroll(&voices)
                                // GPUI bubbles the wheel to the page too; our own scroll already ran, so stop it here.
                                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                                .child(self.voice_list(&t, cx))
                                .child(scrollbar(&voices, &t)))
                            .into_any_element(),
                    ]).into_iter().flatten())
                    .collect(),
                )
                .into_any_element(),
            ],
            3 => vec![
                section(None, icon::LINK, vec![self.ao3_account_row(&t, cx)])
                .into_any_element(),
            ],
            4 => vec![
                section(Some("Sync with your phone"), icon::REFRESH, vec![self.sync_row(&t, cx)])
                .into_any_element(),
                section(
                    Some("Storage"),
                    icon::FOLDER,
                    vec![setting_row(
                        "Library folder",
                        Some(&format!("{}  ·  {} stories", books_dir.display(), self.books.len())),
                        tonal_button("open-dir", Some(icon::FOLDER), "Open", &t).on_click(cx.listener(move |this, _, _, cx| cx.open_with_system(this.lib.lock().unwrap().books_dir()))),
                        &t,
                    )
                    .into_any_element()],
                )
                .into_any_element(),
            ],
            _ => vec![
                section(
                    None,
                    icon::INFO,
                    vec![div()
                        .px_6()
                        .py_4()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .text_size(px(13.))
                        .text_color(t.muted)
                        .child(div().text_color(t.text).font_weight(FontWeight::SEMIBOLD).child(format!("Fander {}", env!("CARGO_PKG_VERSION"))))
                        .child("Voices: Kokoro-82M (Apache 2.0) via sherpa-onnx. Translation: Opus-MT (CC-BY 4.0, Helsinki-NLP) via candle. Downloads: AO3 directly, other sites through FicHub.")
                        .child("Fonts: Figtree, Inter, Space Grotesk, PT Serif, Crimson Text, Atkinson Hyperlegible (SIL OFL). Icons: Phosphor (MIT).")
                        .child(div().mt_3().flex().child(outlined_button("about-update", Some(icon::REFRESH), "Check for updates", &t).on_click(cx.listener(|this, _, _, cx| this.check_for_update(true, cx)))))
                        .into_any_element()],
                )
                .into_any_element(),
            ],
        };
        let tabs = ["General", "Reading", "Read aloud", "Accounts", "Sync & storage", "About"];
        let hover = alpha(t.text, 0.06);
        let tab_list = div().flex().flex_col().gap_1().w(px(200.)).flex_none().children(tabs.iter().enumerate().map(|(i, name)| {
            div()
                .id(("set-tab", i))
                .h(px(44.))
                .px_4()
                .flex()
                .items_center()
                .rounded(t.ctl())
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .map(|d| if i == tab { d.bg(t.secondary_container).text_color(t.on_secondary_container) } else { d.text_color(t.muted).hover(move |s| s.bg(hover)) })
                .child(*name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.tab = i;
                    cx.notify();
                }))
        }));
        let content = div()
            .flex()
            .flex_col()
            .gap_8()
            .w_full()
            .max_w(px(1040.))
            .child(div().child(large_title("Settings", &t)).child(div().mt_1().text_size(px(14.)).text_color(t.muted).child("Everything stays on this computer.")))
            .child(div().flex().items_start().gap_8().child(tab_list).child(div().flex_1().min_w_0().flex().flex_col().gap_8().children(sections)));

        let scroll = self.scroll("settings");
        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(page(content))
            .child(scrollbar(&scroll, &t))
    }
}

impl Fander {
    fn sync_row(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let Some((server, _)) = &self.sync else {
            return setting_row(
                "Wi-Fi sync",
                Some("Copies stories and reading positions to your phone over Wi-Fi. No cloud involved."),
                tonal_button("sync-start", Some(icon::REFRESH), "Start", t).on_click(cx.listener(|this, _, _, cx| this.start_sync(cx))),
                t,
            )
            .into_any_element();
        };
        let code = format!("{} {}", &server.code[..3], &server.code[3..]);
        div()
            .px_6()
            .py_5()
            .flex()
            .items_center()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child("On your phone, open Settings > Sync with computer and enter this code"))
                    .child(div().text_size(px(13.)).text_color(t.muted).child(format!(
                        "Keep this open while it syncs. If the phone can't find this computer, type its address: {}",
                        server.address
                    ))),
            )
            .child(div().font_family(t.title_font()).text_size(px(34.)).font_weight(FontWeight::BOLD).text_color(t.primary).child(code))
            .child(outlined_button("sync-stop", None, "Stop", t).on_click(cx.listener(|this, _, _, cx| {
                this.sync = None;
                cx.notify();
            })))
            .into_any_element()
    }

    fn start_sync(&mut self, cx: &mut Context<Self>) {
        match fander_core::sync::serve(self.lib.clone()) {
            Ok(server) => self.sync = Some((server, 0)),
            Err(e) => self.notify_user(format!("Couldn't start sync: {e:#}"), Tone::Error, cx),
        }
        cx.notify();
    }

    /// Reloads the library after the phone synced; notices the server stopping itself.
    pub(crate) fn tick_sync(&mut self, cx: &mut Context<Self>) {
        use std::sync::atomic::Ordering;
        let Some((server, seen)) = &mut self.sync else { return };
        if server.stopped.load(Ordering::Relaxed) {
            self.sync = None;
            return self.notify_user("Sync stopped after too many wrong codes. Start it again to get a new code.", Tone::Error, cx);
        }
        let n = server.syncs.load(Ordering::Relaxed);
        if n != *seen {
            *seen = n;
            self.refresh();
            self.notify_user("Synced with your phone.", Tone::Success, cx);
        }
    }
}

impl Fander {
    /// Settings' row for the AO3 account: who is logged in, and a way to the account page.
    fn ao3_account_row(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let user = self.lib.lock().unwrap().setting("ao3_user").unwrap_or_default();
        let desc = match (self.ao3_cookie().is_some(), user.is_empty()) {
            (true, true) => "Logged in with a pasted session".to_string(),
            (true, false) => format!("Logged in as {user}"),
            (false, _) => "Not logged in. Log in to also find works AO3 shows only to members.".to_string(),
        };
        setting_row("AO3 account", Some(&desc), tonal_button("ao3-open", None, "Manage", t).on_click(cx.listener(|this, _, _, cx| this.open_ao3(cx))), t).into_any_element()
    }

    /// The AO3 account page: why to log in, then the log-in card (or who is logged in), and the
    /// session-cookie box folded under "Trouble logging in?".
    pub(crate) fn render_ao3(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let back_to = self.settings.ao3_back;
        let back = text_button("ao3-back", Some(icon::BACK), if back_to == crate::Page::Find { "Find stories" } else { "Settings" }, &t)
            .on_click(cx.listener(move |this, _, _, cx| this.go(back_to, cx)));
        let user = self.lib.lock().unwrap().setting("ao3_user").unwrap_or_default();
        let logged_in = self.ao3_cookie().is_some();
        let busy = self.settings.logging_in;
        let shown = !self.settings.ao3_password.read(cx).is_masked();
        let label = |text: &'static str| div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(text);

        let account = if logged_in {
            card(&t)
                .p_6()
                .flex()
                .items_center()
                .gap_4()
                .child(div().size(px(48.)).flex_none().rounded(t.full()).flex().items_center().justify_center().bg(t.primary_container).child(icon(icon::USER, 24., t.on_primary_container)))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().text_size(px(18.)).font_weight(FontWeight::BOLD).child(if user.is_empty() { "Using a pasted session".to_string() } else { user }))
                        .child(div().text_size(px(13.)).text_color(t.muted).child("Logged in on this computer")),
                )
                .child(outlined_button("ao3-logout", None, "Log out", &t).on_click(cx.listener(|this, _, _, cx| {
                    this.log_out_ao3(cx);
                    cx.notify();
                })))
                .into_any_element()
        } else {
            card(&t)
                .p_6()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).mb_2().child("Log in"))
                .child(label("User name or email"))
                .child(self.settings.ao3_login.clone())
                .child(label("Password").mt_2())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(self.settings.ao3_password.clone()))
                        .child(
                            div()
                                .id("ao3-show")
                                .size(px(40.))
                                .flex_none()
                                .rounded(t.ctl())
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .when(shown, |d| d.bg(alpha(t.primary, 0.16)))
                                .child(icon(icon::EYE, 20., if shown { t.primary } else { t.muted }))
                                .tooltip(move |_, cx| cx.new(|_| crate::pages::library::Tip(if shown { "Hide password" } else { "Show password" })).into())
                                .on_click(cx.listener(move |this, _, _, cx| this.settings.ao3_password.update(cx, |i, cx| i.set_masked(shown, cx)))),
                        ),
                )
                .when_some(self.settings.ao3_error.clone(), |d, e| {
                    d.child(div().mt_2().p_3().rounded(t.r(12.)).bg(t.danger_container).text_color(t.on_danger_container).text_size(px(13.)).child(e))
                })
                .child(
                    filled_button("ao3-login", None, if busy { "Logging in…" } else { "Log in" }, &t)
                        .mt_4()
                        .h(px(48.))
                        .justify_center()
                        .when(busy, |b| b.child(spinner("ao3-login-spin", 16., t.on_primary, &t)))
                        .when(!busy, |b| b.on_click(cx.listener(|this, _, _, cx| this.log_in_ao3(cx)))),
                )
                .child(div().mt_2().text_size(px(13.)).line_height(relative(1.5)).text_color(t.muted).child("Your password goes only to AO3 and isn't kept. The session stays on this computer until you log out."))
                .into_any_element()
        };
        let trouble = self.settings.ao3_trouble;
        let content = div()
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .max_w(px(560.))
            .child(div().flex().ml(px(-12.)).child(back))
            .child(
                div()
                    .child(large_title("AO3 account", &t))
                    .child(div().mt_2().text_size(px(15.)).line_height(relative(1.5)).text_color(t.muted).child(if logged_in {
                        "You're logged in, so Fander also finds AO3 works that are for members only."
                    } else {
                        "Log in and Fander also finds AO3 works that are for members only."
                    })),
            )
            .child(account)
            .when(!logged_in, |d| {
                d.child(
                    div()
                        .id("ao3-trouble")
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_1()
                        .cursor_pointer()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Trouble logging in?")
                        .child(icon(if trouble { icon::CHEVRON_DOWN } else { icon::CHEVRON_RIGHT }, 18., t.muted))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings.ao3_trouble = !this.settings.ao3_trouble;
                            cx.notify();
                        })),
                )
                .when(trouble, |d| {
                    d.child(div().px_1().text_size(px(14.)).line_height(relative(1.5)).text_color(t.muted).child(
                        "Log in to archiveofourown.org in a browser, copy the value of its _otwarchive_session cookie and paste it here. It is stored only on this computer.",
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_1().child(self.settings.cookie.clone()))
                            .child(tonal_button("save-cookie", None, "Save", &t).on_click(cx.listener(|this, _, _, cx| this.save_cookie(cx)))),
                    )
                })
            });
        let scroll = self.scroll("ao3");
        div().id("ao3").size_full().overflow_y_scroll().track_scroll(&scroll).child(page(content)).child(scrollbar(&scroll, &t))
    }
}
