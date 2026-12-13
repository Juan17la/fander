//! Settings: profile, appearance, reading, languages, read-aloud model, sources, storage, about.

use crate::Fander;
use crate::assets::icon;
use crate::input::{Submit, TextInput};
use crate::theme::{AppTheme, Prefs, SWATCHES, Theme, parse_hex};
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
        Self { name, cookie, ao3_login, ao3_password, logging_in: false, primary_hex, secondary_hex }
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
        self.notify_user("Name saved.", false, cx);
    }

    fn save_cookie(&mut self, cx: &mut Context<Self>) {
        let text = self.settings.cookie.read(cx).text();
        let text = text.trim();
        // Accept a bare value or a full "name=value" cookie string.
        let cookie = if text.is_empty() || text.contains('=') { text.to_string() } else { format!("_otwarchive_session={text}") };
        {
            let lib = self.lib.lock().unwrap();
            let _ = lib.set_setting("ao3_cookie", &cookie);
            // A pasted session belongs to no name Fander knows.
            let _ = lib.set_setting("ao3_user", "");
        }
        self.settings.cookie.update(cx, |i, cx| i.set_text("", cx));
        self.notify_user(if cookie.is_empty() { "AO3 session removed." } else { "AO3 session saved." }, false, cx);
    }

    pub(crate) fn log_in_ao3(&mut self, cx: &mut Context<Self>) {
        let login = self.settings.ao3_login.read(cx).text();
        let password = self.settings.ao3_password.read(cx).text();
        if login.trim().is_empty() || password.is_empty() {
            return self.notify_user("Type your AO3 user name and password.", false, cx);
        }
        if self.settings.logging_in {
            return;
        }
        self.settings.logging_in = true;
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
                        this.settings.ao3_password.update(cx, |i, cx| i.set_text("", cx));
                        this.notify_user(&format!("Logged in to AO3 as {user}."), false, cx);
                    }
                    Err(e) => this.notify_user(&format!("{e:#}"), false, cx),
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
        self.notify_user("Logged out of AO3.", false, cx);
    }

    fn apply_hex(&mut self, primary: bool, cx: &mut Context<Self>) {
        let input = if primary { &self.settings.primary_hex } else { &self.settings.secondary_hex };
        match parse_hex(&input.read(cx).text()) {
            Some(hex) => self.update_prefs(cx, |p| if primary { p.primary = hex } else { p.secondary = hex }),
            None => self.notify_user("Use a color like #5E5CE6.", true, cx),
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
                    Ok(()) => this.notify_user("Voices removed.", false, cx),
                    Err(e) => this.notify_user(format!("Could not remove voices: {e:#}"), true, cx),
                }
            },
            cx,
        );
    }

    pub(crate) fn render_settings(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let p = self.prefs.clone();
        let weak = cx.entity().downgrade();
        let handler = |f: fn(&mut Prefs)| -> Handler {
            let weak = weak.clone();
            Rc::new(move |_, cx| {
                weak.update(cx, |this, cx| this.update_prefs(cx, f)).ok();
            })
        };
        let section = |title: &'static str, ic: &'static str, rows: Vec<AnyElement>| {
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
                .child(div().flex().items_center().gap_2().px_2().child(icon(ic, 20., t.primary)).child(section_heading(title, &t)))
                .child(body)
        };
        let swatch_row = |primary: bool, cx: &mut Context<Self>| {
            let current = if primary { p.primary } else { p.secondary };
            let input = if primary { self.settings.primary_hex.clone() } else { self.settings.secondary_hex.clone() };
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().flex().flex_wrap().gap_2().children(SWATCHES.iter().map(|(hex, _)| {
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

        let content = div()
            .flex()
            .flex_col()
            .gap_8()
            .w_full()
            .max_w(px(820.))
            .child(div().child(large_title("Settings", &t)).child(div().mt_1().text_size(px(14.)).text_color(t.muted).child("Everything stays on this computer.")))
            .child(section(
                "Profile",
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
            ))
            .child(section(
                "Appearance",
                icon::PALETTE,
                vec![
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
            ))
            .child(section("Reading", icon::TYPE, vec![self.typography(&t, cx).into_any_element()]))
            .child(section("Languages", icon::TRANSLATE, self.language_rows(&t, cx)))
            .child(section(
                "Read aloud",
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
                        .child(div().id("set-voices").h(px(360.)).overflow_y_scroll()
                            // GPUI bubbles the wheel to the page too; our own scroll already ran, so stop it here.
                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                            .child(self.voice_list(&t, cx)))
                        .into_any_element(),
                ]).into_iter().flatten())
                .collect(),
            ))
            .child(section(
                "Sources",
                icon::LINK,
                std::iter::once(self.ao3_account_row(&t, cx))
                    .chain(self.ao3_cookie().is_none().then(|| setting_row(
                        "AO3 session cookie",
                        Some("If logging in doesn't work, copy the _otwarchive_session cookie for archiveofourown.org from your browser and paste it here instead. Stored only on this computer."),
                        div()
                            .flex()
                            .gap_2()
                            .child(div().w(px(220.)).child(self.settings.cookie.clone()))
                            .child(tonal_button("save-cookie", None, "Save", &t).on_click(cx.listener(|this, _, _, cx| this.save_cookie(cx)))),
                        &t,
                    )
                    .into_any_element()))
                    .collect(),
            ))
            .child(section("Sync with your phone", icon::REFRESH, vec![self.sync_row(&t, cx)]))
            .child(section(
                "Storage",
                icon::FOLDER,
                vec![setting_row(
                    "Library folder",
                    Some(&format!("{}  ·  {} stories", books_dir.display(), self.books.len())),
                    tonal_button("open-dir", Some(icon::FOLDER), "Open", &t).on_click(cx.listener(move |this, _, _, cx| cx.open_with_system(this.lib.lock().unwrap().books_dir()))),
                    &t,
                )
                .into_any_element()],
            ))
            .child(section(
                "About",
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
                    .child("Fonts: Figtree, PT Serif, Crimson Text, Atkinson Hyperlegible (SIL OFL). Icons: Phosphor (MIT).")
                    .into_any_element()],
            ));

        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .child(div().flex().justify_center().px_10().pt_10().pb_16().child(content))
    }
}

impl Fander {
    fn sync_row(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let Some((server, _)) = &self.sync else {
            return setting_row(
                "Wi-Fi sync",
                Some("Copy stories and reading positions between this computer and your phone over your Wi-Fi. Nothing goes to the cloud, and nothing is downloaded again."),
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
            .child(div().font_family("PT Serif").text_size(px(34.)).font_weight(FontWeight::BOLD).text_color(t.primary).child(code))
            .child(outlined_button("sync-stop", None, "Stop", t).on_click(cx.listener(|this, _, _, cx| {
                this.sync = None;
                cx.notify();
            })))
            .into_any_element()
    }

    fn start_sync(&mut self, cx: &mut Context<Self>) {
        match fander_core::sync::serve(self.lib.clone()) {
            Ok(server) => self.sync = Some((server, 0)),
            Err(e) => self.notify_user(format!("Couldn't start sync: {e:#}"), true, cx),
        }
        cx.notify();
    }

    /// Reloads the library after the phone synced; notices the server stopping itself.
    pub(crate) fn tick_sync(&mut self, cx: &mut Context<Self>) {
        use std::sync::atomic::Ordering;
        let Some((server, seen)) = &mut self.sync else { return };
        if server.stopped.load(Ordering::Relaxed) {
            self.sync = None;
            return self.notify_user("Sync stopped after too many wrong codes. Start it again to get a new code.", true, cx);
        }
        let n = server.syncs.load(Ordering::Relaxed);
        if n != *seen {
            *seen = n;
            self.refresh();
            self.notify_user("Synced with your phone.", false, cx);
        }
    }
}

impl Fander {
    /// Logged in: who, and Log out. Logged out: user name, password and Log in.
    fn ao3_account_row(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let user = self.lib.lock().unwrap().setting("ao3_user").unwrap_or_default();
        if self.ao3_cookie().is_some() {
            let who = if user.is_empty() { "a pasted session".to_string() } else { user };
            return setting_row(
                "AO3 account",
                Some(&format!("Logged in as {who}. Searches and downloads also find works AO3 shows only to members.")),
                outlined_button("ao3-logout", None, "Log out", t).on_click(cx.listener(|this, _, _, cx| this.log_out_ao3(cx))),
                t,
            )
            .into_any_element();
        }
        let busy = self.settings.logging_in;
        setting_row(
            "AO3 account",
            Some("Log in to also find works AO3 shows only to members. Your password goes only to AO3 and isn't kept; the session stays on this computer."),
            div()
                .flex()
                .gap_2()
                .child(div().w(px(180.)).child(self.settings.ao3_login.clone()))
                .child(div().w(px(160.)).child(self.settings.ao3_password.clone()))
                .child(
                    filled_button("ao3-login", None, if busy { "Logging in…" } else { "Log in" }, t)
                        .when(busy, |b| b.child(spinner("ao3-login-spin", 16., t.on_primary, t)))
                        .when(!busy, |b| b.on_click(cx.listener(|this, _, _, cx| this.log_in_ao3(cx)))),
                ),
            t,
        )
        .into_any_element()
    }
}
