//! Languages: the ones the user reads and listens in (which voices are offered, what the reader
//! can translate into) and the translation model behind each, downloaded only for the languages
//! picked. Shared by onboarding and Settings.

use crate::Fander;
use crate::assets::icon;
use crate::theme::Theme;
use crate::widgets::*;
use fander_core::{translate, tts};
use gpui::prelude::FluentBuilder;
use gpui::*;

pub(crate) fn lang_name(code: &str) -> &'static str {
    translate::lang(code).map_or("this language", |l| l.name)
}

impl Fander {
    /// Adds or removes a language (one always stays). The voice follows when it no longer fits.
    pub(crate) fn toggle_language(&mut self, code: &'static str, cx: &mut Context<Self>) {
        let on = self.prefs.languages.iter().any(|l| l == code);
        if on && self.prefs.languages.len() == 1 {
            return self.notify_user("Keep at least one language.", false, cx);
        }
        self.update_prefs(cx, |p| {
            if on {
                p.languages.retain(|l| l != code);
            } else {
                p.languages.push(code.into());
            }
            if !p.languages.iter().any(|l| l == tts::voice_language(p.voice)) {
                p.voice = translate::voice_for(&p.languages[0], p.voice);
            }
        });
    }

    /// Ensures the model translating into `code` exists (downloading it once), then runs `then`.
    pub(crate) fn with_translation_model(&mut self, code: &'static str, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) {
        if translate::model_installed(code) {
            return then(self, cx);
        }
        if self.tr_installing.lock().unwrap().is_some() {
            return self.notify_user("A translation is still downloading…", false, cx);
        }
        *self.tr_installing.lock().unwrap() = Some((code, 0));
        let progress = self.tr_installing.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let p = progress.clone();
                    let r = translate::install_model(code, move |done, total| {
                        if total > 0 {
                            *p.lock().unwrap() = Some((code, (done * 100 / total) as u8));
                        }
                    });
                    *progress.lock().unwrap() = None;
                    r
                })
                .await;
            this.update(cx, |this, cx| match res {
                Ok(()) => {
                    this.notify_user(format!("Translation into {} installed.", lang_name(code)), false, cx);
                    then(this, cx);
                }
                Err(e) => this.notify_user(format!("Translation download failed: {e:#}"), true, cx),
            })
            .ok();
        })
        .detach();
    }

    fn remove_translation_model(&mut self, code: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Remove translation into {}?", lang_name(code)),
            Some(&format!("Frees about {} MB. You can download it again any time.", translate::MODEL_MB)),
            &["Remove", "Cancel"],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if answer.await.ok() != Some(0) {
                return;
            }
            this.update(cx, |this, cx| {
                this.set_translation(None, cx);
                this.translator.unload();
                match translate::remove_model(code) {
                    Ok(()) => this.notify_user("Translation removed.", false, cx),
                    Err(e) => this.notify_user(format!("Could not remove it: {e:#}"), true, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// One row per language: picked or not, and its translation model (download, progress, remove).
    pub(crate) fn language_rows(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let installing = *self.tr_installing.lock().unwrap();
        translate::LANGS
            .iter()
            .map(|l| {
                let code = l.code;
                let on = self.prefs.languages.iter().any(|c| c == code);
                let installed = translate::model_installed(code);
                let desc = match (installed, installing) {
                    (_, Some((c, pct))) if c == code => format!("Downloading translation… {pct}%"),
                    (true, _) => format!("Translation installed · {} MB", translate::model_size(code) / 1_000_000),
                    _ if code == "en" => format!("Voices included. Optional: translate Spanish, Portuguese and French stories into English (~{} MB).", translate::MODEL_MB),
                    _ => format!("Voices included. Optional: translate English stories into {} (~{} MB).", l.name, translate::MODEL_MB),
                };
                let model = match (installed, installing) {
                    (_, Some((c, pct))) if c == code => div().w(px(120.)).child(progress_bar(pct as f32 / 100., t.primary, t.surface_top, 4.)).into_any_element(),
                    (true, _) => icon_button(SharedString::from(format!("lang-rm-{code}")), icon::TRASH, t)
                        .on_click(cx.listener(move |this, _, window, cx| this.remove_translation_model(code, window, cx)))
                        .into_any_element(),
                    _ if on => tonal_button(SharedString::from(format!("lang-dl-{code}")), Some(icon::DOWNLOAD), "Translation", t)
                        .on_click(cx.listener(move |this, _, _, cx| this.with_translation_model(code, cx, |_, _| {})))
                        .into_any_element(),
                    _ => div().into_any_element(),
                };
                setting_row(
                    l.name,
                    Some(&desc),
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(model)
                        .child(switch(SharedString::from(format!("lang-{code}")), on, t).on_click(cx.listener(move |this, _, _, cx| this.toggle_language(code, cx)))),
                    t,
                )
                .when(!on, |d| d.opacity(0.75))
                .into_any_element()
            })
            .collect()
    }
}
