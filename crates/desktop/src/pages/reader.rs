//! Reader: virtualized chapter view, typography/voice/contents panels, scroll or page
//! layout, and read-aloud with live sentence highlight.

use crate::Fander;
use crate::assets::icon;
use crate::theme::{FONTS, PAGE_THEMES, ReadMode, Theme, alpha, cover_colors};
use crate::widgets::*;
use fander_core::book::{self, BlockKind, Document};
use fander_core::{translate, tts};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    None,
    Contents,
    Typography,
    Voices,
    Speed,
    Translate,
    /// The top bar's headphones while reading aloud: sentence controls, speed, voice, Turn off.
    ReadAloud,
}

pub struct Reader {
    id: i64,
    title: String,
    /// What is shown: `original`, with the current chapter translated while `translation` is on.
    doc: Arc<Document>,
    original: Arc<Document>,
    /// Language the book is written in (guessed from its text).
    lang: Option<&'static str>,
    translation: Option<Translation>,
    /// Read-aloud waits for the chapter's translation, then starts at this (block, byte).
    narrate_after: Option<(usize, usize)>,
    chapter: usize,
    list: ListState,
    /// offsets[c] = blocks before chapter c; last item = total blocks.
    offsets: Vec<usize>,
    narration: Option<Narration>,
    saved: (usize, usize),
    /// Last sentence read aloud: where Play and voice/speed changes pick up again.
    resume: Option<Spot>,
    /// Voice/speed changed mid-read: restart from `resume` at this moment (debounced).
    restart_at: Option<Instant>,
    /// For detecting a double-click on a sentence: (block, sentence, when).
    last_click: Option<(usize, usize, Instant)>,
    /// Read-aloud is on for this visit (the top bar's headphones): the control pill shows.
    tts: bool,
    /// The top bars and the pill hide once the mouse has been still until this moment.
    bar_until: Instant,
    bar_hidden: bool,
    pub panel: Panel,
    /// Reading time: last time logged, and last time the reader moved (scrolled or turned a page).
    beat: Instant,
    active_at: Instant,
}

/// Reading time is logged in beats; with no scrolling or read-aloud for `IDLE`, it stops counting.
const BEAT: Duration = Duration::from_secs(30);
const IDLE: Duration = Duration::from_secs(5 * 60);

/// How long the top bars and the read-aloud pill stay after the mouse stops.
const BAR_IDLE: Duration = Duration::from_secs(4);

struct Translation {
    to: &'static str,
    /// Chapter being translated, translator run id, sentences done of total (for the dialog).
    chapter: usize,
    job: u64,
    done: usize,
    total: usize,
    /// The chapter is shown translated (all at once, never half).
    finished: bool,
}

#[derive(Clone)]
struct Spot {
    chapter: usize,
    block: usize,
    range: Range<usize>,
}

struct Narration {
    /// Speaker run id; states from other runs are ignored.
    job: u64,
    chapter: usize,
    /// For each spoken item: (block index, sentence byte range).
    map: Vec<(usize, Range<usize>)>,
    current: Option<usize>,
    paused: bool,
    /// Audio has started (until then the play button shows a spinner).
    speaking: bool,
}

impl Reader {
    fn top_block(&self) -> usize {
        self.list.logical_scroll_top().item_ix
    }

    fn go_to(&mut self, chapter: usize, block: usize) {
        self.chapter = chapter.min(self.doc.chapters.len() - 1);
        self.list.reset(self.doc.chapters[self.chapter].blocks.len());
        self.list.scroll_to(ListOffset { item_ix: block, offset_in_item: px(0.) });
    }

    fn progress(&self) -> f64 {
        let total = *self.offsets.last().unwrap_or(&1) as f64;
        ((self.offsets[self.chapter] + self.top_block()) as f64 / total.max(1.)).clamp(0., 1.)
    }
}

impl Fander {
    pub(crate) fn open_book(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(entry) = self.books.iter().find(|b| b.id == id).cloned() else { return };
        if self.opening.is_some() {
            return;
        }
        self.opening = Some(entry.meta.title.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (path, title) = (entry.path.clone(), entry.meta.title.clone());
            let res = cx.background_executor().spawn(async move { book::open_titled(&path, &title) }).await;
            this.update(cx, |this, cx| match res {
                Ok(_) if this.opening.is_none() => {} // the user went back while it was opening
                Ok(doc) => {
                    this.opening = None;
                    let mut offsets = vec![0];
                    for c in &doc.chapters {
                        offsets.push(offsets.last().unwrap() + c.blocks.len());
                    }
                    let sample: String = doc.chapters.iter().flat_map(|c| &c.blocks).take(200).map(|b| b.text.as_str()).collect::<Vec<_>>().join(" ");
                    let doc = Arc::new(doc);
                    let mut r = Reader {
                        id,
                        title: entry.meta.title.clone(),
                        original: doc.clone(),
                        doc,
                        lang: translate::detect(&sample),
                        translation: None,
                        narrate_after: None,
                        chapter: 0,
                        list: ListState::new(0, ListAlignment::Top, px(1500.)),
                        offsets,
                        narration: None,
                        saved: (entry.chapter as usize, entry.block as usize),
                        resume: None,
                        restart_at: None,
                        last_click: None,
                        tts: false,
                        bar_until: Instant::now() + BAR_IDLE,
                        bar_hidden: false,
                        panel: Panel::None,
                        beat: Instant::now(),
                        active_at: Instant::now(),
                    };
                    r.go_to(entry.chapter as usize, entry.block as usize);
                    this.reader = Some(r);
                    this.speaker.warm_up(this.reading_voice());
                    this.go(this.page, cx);
                }
                Err(e) => {
                    this.opening = None;
                    this.notify_user(format!("Cannot open this book: {e:#}"), true, cx)
                }
            })
            .ok();
        })
        .detach();
    }

    fn close_book(&mut self, cx: &mut Context<Self>) {
        self.speaker.stop();
        self.translator.unload();
        self.save_progress();
        self.log_reading(true);
        self.reader = None;
        self.refresh();
        cx.notify();
    }

    fn save_progress(&mut self) {
        let Some(r) = self.reader.as_mut() else { return };
        let pos = (r.chapter, r.top_block());
        if pos != r.saved {
            r.saved = pos;
            r.active_at = Instant::now();
            let _ = self.lib.lock().unwrap().set_progress(r.id, pos.0, pos.1, r.progress());
        }
    }

    fn jump_to_chapter(&mut self, chapter: usize, block: usize, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_mut() else { return };
        if chapter >= r.doc.chapters.len() {
            return;
        }
        self.speaker.stop();
        r.narration = None;
        r.narrate_after = None;
        r.restart_at = None;
        r.go_to(chapter, block);
        self.save_progress();
        cx.notify();
    }

    fn change_chapter(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_ref() else { return };
        let target = r.chapter as isize + delta;
        if target >= 0 {
            self.jump_to_chapter(target as usize, 0, cx);
        }
    }

    /// Page layout: move one screen forward/back, crossing into the next/previous chapter at the ends.
    fn page_turn(&mut self, dir: isize, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_mut() else { return };
        let view = r.list.viewport_bounds();
        let step = (view.size.height - px(48.)).max(px(100.));
        if dir > 0 {
            let last = r.doc.chapters[r.chapter].blocks.len().saturating_sub(1);
            let at_end = r.list.bounds_for_item(last).is_some_and(|b| b.bottom() <= view.bottom() + px(1.));
            if at_end {
                return self.change_chapter(1, cx);
            }
            r.list.scroll_by(step);
        } else {
            let top = r.list.logical_scroll_top();
            if top.item_ix == 0 && top.offset_in_item <= px(1.) {
                if r.chapter > 0 {
                    let prev = r.chapter - 1;
                    let last = r.doc.chapters[prev].blocks.len().saturating_sub(1);
                    self.jump_to_chapter(prev, last, cx);
                }
                return;
            }
            r.list.scroll_by(-step);
        }
        cx.notify();
    }

    /// Reads aloud from the sentence at byte `from` of `block` (current chapter); while the chapter
    /// is being translated, from the moment it's done.
    fn narrate_from(&mut self, block: usize, from: usize, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_mut() else { return };
        r.tts = true; // a double-click or Space starts it too: show the pill so it can be paused
        if r.translation.as_ref().is_some_and(|tr| tr.chapter != r.chapter || !tr.finished) {
            r.narrate_after = Some((block, from)); // `tick_translation` starts it
            return cx.notify();
        }
        r.narrate_after = None;
        self.with_model(cx, move |this, cx| {
            let voice = this.reading_voice();
            let Some(r) = this.reader.as_mut() else { return };
            r.restart_at = None;
            let ch = &r.doc.chapters[r.chapter];
            let mut map = vec![];
            let mut items = vec![];
            for (bi, b) in ch.blocks.iter().enumerate().skip(block) {
                if b.kind == BlockKind::Rule {
                    continue;
                }
                for s in b.sentences().into_iter().filter(|s| bi > block || s.end > from) {
                    // Short first clause and even slices of long sentences, so audio starts sooner.
                    let pieces: Vec<_> = tts::speech_pieces(&b.text[s.clone()], map.is_empty()).into_iter().map(|r| s.start + r.start..s.start + r.end).collect();
                    for p in pieces {
                        items.push(b.text[p.clone()].replace('\n', " "));
                        map.push((bi, p));
                    }
                }
            }
            let job = this.speaker.speak(items, voice, this.prefs.speed);
            // Highlight where reading starts right away, before the first audio is ready.
            let first = map.first().cloned();
            if let Some((b, range)) = &first {
                r.resume = Some(Spot { chapter: r.chapter, block: *b, range: range.clone() });
                r.list.scroll_to_reveal_item(*b);
            }
            r.narration = Some(Narration { job, chapter: r.chapter, map, current: first.map(|_| 0), paused: false, speaking: false });
            cx.notify();
        });
    }

    /// Turns read-aloud on or off; off stops any narration and hides its controls everywhere.
    pub(crate) fn set_read_aloud(&mut self, on: bool, cx: &mut Context<Self>) {
        self.update_prefs(cx, |p| p.read_aloud = on);
        if !on {
            self.stop_narration(cx);
        }
    }

    /// Top bar headphones while read-aloud is off: on for this visit, reading from the top of the page.
    fn start_reading(&mut self, cx: &mut Context<Self>) {
        self.show_bar(cx);
        self.toggle_play(cx);
    }

    /// The read-aloud sheet's Turn off: stops, and the pill goes until the headphones are pressed again.
    fn stop_reading(&mut self, cx: &mut Context<Self>) {
        self.stop_narration(cx);
        if let Some(r) = self.reader.as_mut() {
            r.tts = false;
            r.panel = Panel::None;
        }
    }

    /// Mouse moved over the reader: bring the top bars and the pill back for a few seconds.
    fn show_bar(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_mut() else { return };
        r.bar_until = Instant::now() + BAR_IDLE;
        if r.bar_hidden {
            r.bar_hidden = false;
            cx.notify();
        }
    }

    fn toggle_play(&mut self, cx: &mut Context<Self>) {
        if !self.prefs.read_aloud {
            return;
        }
        let Some(r) = self.reader.as_mut() else { return };
        match r.narration.as_mut() {
            Some(n) => {
                n.paused = !n.paused;
                self.speaker.set_paused(n.paused);
                cx.notify();
            }
            // Waiting for the translation: Play again cancels.
            None if r.narrate_after.is_some() => {
                r.narrate_after = None;
                cx.notify();
            }
            None => {
                // Resume where reading stopped if that spot is on screen; else from the top of the page.
                let top = r.top_block();
                let (block, from) = r
                    .resume
                    .as_ref()
                    .filter(|s| s.chapter == r.chapter && (top..top + 20).contains(&s.block))
                    .map_or((top, 0), |s| (s.block, s.range.start));
                self.narrate_from(block, from, cx);
            }
        }
    }

    fn stop_narration(&mut self, cx: &mut Context<Self>) {
        self.speaker.stop();
        if let Some(r) = self.reader.as_mut() {
            r.narration = None;
            r.narrate_after = None;
            r.restart_at = None;
        }
        cx.notify();
    }

    /// Skip to the previous/next sentence while reading aloud.
    fn step_sentence(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_ref() else { return };
        let Some(n) = r.narration.as_ref() else { return };
        let i = (n.current.unwrap_or(0) as isize + delta).clamp(0, n.map.len() as isize - 1) as usize;
        let (block, range) = n.map[i].clone();
        self.speaker.stop();
        self.narrate_from(block, range.start, cx);
    }

    /// Voice or speed changed: cut the audio now, pick up from the same sentence shortly after.
    fn restart_narration(&mut self) {
        let Some(r) = self.reader.as_mut() else { return };
        if r.narration.is_some() || r.restart_at.is_some() {
            self.speaker.stop();
            r.narration = None;
            r.restart_at = Some(Instant::now() + Duration::from_millis(700));
        }
    }

    pub(crate) fn set_voice(&mut self, voice: i32, cx: &mut Context<Self>) {
        self.update_prefs(cx, |p| p.voice = voice);
        self.restart_narration();
        if self.reader.as_ref().is_none_or(|r| r.narration.is_none() && r.restart_at.is_none()) {
            self.speaker.warm_up(self.reading_voice());
        }
    }

    /// The voice that reads the page: the chosen one, unless the page is in a language it can't speak.
    pub(crate) fn reading_voice(&self) -> i32 {
        let lang = self.reader.as_ref().and_then(|r| r.translation.as_ref().map(|tr| tr.to).or(r.lang));
        lang.map_or(self.prefs.voice, |l| translate::voice_for(l, self.prefs.voice))
    }

    /// Shows the book translated into `to` (downloading that model first if needed), or the original.
    pub(crate) fn set_translation(&mut self, to: Option<&'static str>, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_mut() else { return };
        if r.translation.as_ref().map(|tr| tr.to) == to {
            return;
        }
        let Some(to) = to else {
            self.stop_narration(cx);
            self.translator.stop();
            let r = self.reader.as_mut().unwrap();
            r.translation = None;
            r.doc = r.original.clone();
            r.list.splice(0..r.list.item_count(), r.doc.chapters[r.chapter].blocks.len());
            return cx.notify();
        };
        if let Some(from) = r.lang.filter(|f| !translate::can_translate(f, to)) {
            let msg = format!("{} stories can't be translated into {} yet.", crate::pages::languages::lang_name(from), crate::pages::languages::lang_name(to));
            return self.notify_user(msg, true, cx);
        }
        self.with_translation_model(to, cx, move |this, cx| {
            this.stop_narration(cx);
            let Some(r) = this.reader.as_mut() else { return };
            r.doc = r.original.clone();
            r.translation = Some(Translation { to, chapter: usize::MAX, job: 0, done: 0, total: 0, finished: false });
            this.tick_translation(cx);
        });
    }

    /// Starts translating the chapter on screen when it changed (and the next ones in the
    /// background), and swaps the whole chapter in once it's done.
    fn tick_translation(&mut self, cx: &mut Context<Self>) {
        let ahead = self.prefs.translate_ahead;
        let Some(r) = self.reader.as_mut() else { return };
        let Some(tr) = r.translation.as_mut() else { return };
        if tr.chapter != r.chapter {
            r.doc = r.original.clone();
            let texts = |c: &book::Chapter| c.blocks.iter().map(|b| b.text.clone()).collect::<Vec<_>>();
            let job = self.translator.translate(texts(&r.original.chapters[r.chapter]), tr.to);
            *tr = Translation { to: tr.to, chapter: r.chapter, job, done: 0, total: 0, finished: false };
            self.translator.translate_ahead(r.original.chapters.iter().skip(r.chapter + 1).take(ahead).map(texts).collect(), tr.to);
            cx.notify(); // a cached chapter is already finished: fall through and show it now
        }
        let st = self.translator.state();
        if st.job != tr.job {
            return;
        }
        if let Some(e) = st.error {
            r.translation = None;
            r.narrate_after = None;
            r.doc = r.original.clone();
            return self.notify_user(format!("Translation error: {e}"), true, cx);
        }
        if (st.done, st.total) != (tr.done, tr.total) {
            (tr.done, tr.total) = (st.done, st.total);
            cx.notify();
        }
        if st.finished && !tr.finished {
            tr.finished = true;
            Arc::make_mut(&mut r.doc).chapters[tr.chapter] = r.original.chapters[tr.chapter].with_texts(&self.translator.blocks());
            let n = r.list.item_count();
            r.list.splice(0..n, n); // every block changed height
            cx.notify();
            if let Some((block, from)) = r.narrate_after.take() {
                self.narrate_from(block, from, cx);
            }
        }
    }

    /// Changes how many chapters are translated ahead, and asks for them right away.
    fn set_translate_ahead(&mut self, n: usize, cx: &mut Context<Self>) {
        self.update_prefs(cx, |p| p.translate_ahead = n);
        let Some(r) = self.reader.as_ref() else { return };
        if let Some(tr) = &r.translation {
            let chapters = r.original.chapters.iter().skip(r.chapter + 1).take(n).map(|c| c.blocks.iter().map(|b| b.text.clone()).collect()).collect();
            self.translator.translate_ahead(chapters, tr.to);
        }
    }

    pub(crate) fn set_speed(&mut self, speed: f32, cx: &mut Context<Self>) {
        self.update_prefs(cx, |p| p.speed = (speed * 20.).round() / 20.);
        self.restart_narration();
    }

    /// Plays a short sample of a voice (only when nothing is being read).
    pub(crate) fn preview_voice(&mut self, voice: i32, cx: &mut Context<Self>) {
        if self.reader.as_ref().is_some_and(|r| r.narration.is_some()) {
            return self.set_voice(voice, cx);
        }
        let name = tts::voice_label(voice).0;
        let sample = match tts::voice_language(voice) {
            "es" => format!("Hola, soy {name}. ¿Te leo una historia?"),
            "pt" => format!("Olá, eu sou {name}. Quer que eu leia uma história?"),
            "fr" => format!("Bonjour, je suis {name}. Je vous lis une histoire ?"),
            _ => format!("Hi, I'm {name}. Shall I read to you?"),
        };
        let speed = self.prefs.speed;
        self.with_model(cx, move |this, _| {
            this.speaker.speak(vec![sample], voice, speed);
        });
    }

    /// Double-click a sentence: read aloud from it.
    fn sentence_clicked(&mut self, block: usize, sentence: usize, start: usize, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_mut() else { return };
        let now = Instant::now();
        let double = r
            .last_click
            .is_some_and(|(b, s, t)| b == block && s == sentence && now.duration_since(t) < Duration::from_millis(500));
        r.last_click = (!double).then_some((block, sentence, now));
        if double {
            self.speaker.stop();
            r.narration = None;
            self.narrate_from(block, start, cx);
        }
    }

    fn set_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        if let Some(r) = self.reader.as_mut() {
            r.panel = if r.panel == panel { Panel::None } else { panel };
            cx.notify();
        }
    }

    pub(crate) fn on_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_ref() else { return };
        let pages = self.prefs.mode == ReadMode::Pages;
        match key {
            "left" if pages => self.page_turn(-1, cx),
            "right" if pages => self.page_turn(1, cx),
            "left" => self.change_chapter(-1, cx),
            "right" => self.change_chapter(1, cx),
            "pageup" => self.page_turn(-1, cx),
            "pagedown" => self.page_turn(1, cx),
            "space" => self.toggle_play(cx),
            "escape" if r.panel != Panel::None => self.set_panel(Panel::None, cx),
            "escape" => self.close_book(cx),
            _ => {}
        }
    }

    /// Logs the time since the last beat if the user is reading (`now`: also a partial beat, on close).
    fn log_reading(&mut self, now: bool) {
        let Some(r) = self.reader.as_mut() else { return };
        let elapsed = r.beat.elapsed();
        if elapsed < BEAT && !now {
            return;
        }
        r.beat = Instant::now();
        let listening = r.narration.as_ref().is_some_and(|n| n.speaking && !n.paused);
        if listening || r.active_at.elapsed() < IDLE {
            let _ = self.lib.lock().unwrap().log_reading(r.id, elapsed.as_secs().min(BEAT.as_secs()) as i64);
        }
    }

    pub(crate) fn tick_reader(&mut self, cx: &mut Context<Self>) {
        self.tick_translation(cx);
        self.log_reading(false);
        let auto_continue = self.prefs.auto_continue;
        let Some(r) = self.reader.as_mut() else { return };
        // Not while a sheet or the speed popover is open: they were opened from the bars.
        if !r.bar_hidden && r.panel == Panel::None && Instant::now() >= r.bar_until {
            r.bar_hidden = true;
            cx.notify();
        }
        if r.restart_at.is_some_and(|t| Instant::now() >= t) {
            r.restart_at = None;
            if let Some(s) = r.resume.clone() {
                if s.chapter != r.chapter {
                    r.go_to(s.chapter, s.block);
                }
                return self.narrate_from(s.block, s.range.start, cx);
            }
        }
        if let Some(n) = r.narration.as_mut() {
            let st = self.speaker.state();
            if st.job != n.job {
                return; // update from a run we already replaced
            }
            if let Some(e) = st.error {
                r.narration = None;
                self.speaker.stop();
                return self.notify_user(format!("Read-aloud error: {e}"), true, cx);
            }
            if st.finished {
                // Chapter done: continue with the next one, like an audiobook.
                let next = n.chapter + 1;
                r.narration = None;
                if auto_continue && next < r.doc.chapters.len() {
                    r.go_to(next, 0);
                    self.narrate_from(0, 0, cx);
                }
                return cx.notify();
            }
            if st.playing.is_some() && !n.speaking {
                n.speaking = true;
                cx.notify();
            }
            if st.playing != n.current && st.playing.is_some() {
                let prev = n.current.map(|i| n.map[i].0);
                n.current = st.playing;
                let (block, range) = n.map[st.playing.unwrap()].clone();
                r.resume = Some(Spot { chapter: n.chapter, block, range });
                // Follow the voice a screen at a time (new paragraph goes to the top), but only while
                // the reader is following it: if they scrolled away, leave the view where they put it.
                let view = r.list.viewport_bounds();
                let on_screen = |ix| r.list.bounds_for_item(ix).is_some_and(|b| b.intersects(&view));
                let fits = r.list.bounds_for_item(block).is_some_and(|b| b.top() >= view.top() && b.bottom() <= view.bottom());
                if prev != Some(block) && prev.is_none_or(on_screen) && !fits {
                    r.list.scroll_to(ListOffset { item_ix: block, offset_in_item: px(0.) });
                }
                cx.notify();
            }
        }
        self.save_progress();
    }

    /// Forwards media keys / headset / system panel buttons to the reader and keeps the panel current.
    pub(crate) fn tick_media(&mut self, cx: &mut Context<Self>) {
        use crate::media::Playing;
        use souvlaki::MediaControlEvent as E;
        let Some(media) = self.media.as_ref() else { return };
        for e in media.events() {
            let playing = self.reader.as_ref().and_then(|r| r.narration.as_ref()).map(|n| !n.paused);
            match e {
                E::Toggle => self.toggle_play(cx),
                E::Play if playing != Some(true) => self.toggle_play(cx),
                E::Pause if playing == Some(true) => self.toggle_play(cx),
                E::Next => self.step_sentence(1, cx),
                E::Previous => self.step_sentence(-1, cx),
                E::Stop => self.stop_narration(cx),
                _ => {}
            }
        }
        let now = match self.reader.as_ref() {
            None => (String::new(), String::new(), String::new(), Playing::Stopped),
            Some(r) => {
                let state = match &r.narration {
                    Some(n) if n.paused => Playing::Paused,
                    Some(_) => Playing::Playing,
                    None if r.restart_at.is_some() => Playing::Playing, // voice/speed change about to pick up again
                    None => Playing::Stopped,
                };
                let chapter = r.narration.as_ref().map_or(r.chapter, |n| n.chapter);
                (r.doc.chapters[chapter].title.clone(), r.title.clone(), tts::voice_label(self.reading_voice()).0, state)
            }
        };
        if let Some(media) = self.media.as_mut() {
            media.show(now);
        }
    }

    fn render_block(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(r) = self.reader.as_ref() else { return div().into_any_element() };
        let Some(b) = r.doc.chapters[r.chapter].blocks.get(ix) else { return div().into_any_element() };
        let t = self.theme.for_page();
        let mark = match &r.narration {
            Some(n) => n.current.map(|c| (n.chapter, n.map[c].0, n.map[c].1.clone())),
            // While a voice change is pending, keep showing where it will pick up.
            None if r.restart_at.is_some() => r.resume.clone().map(|s| (s.chapter, s.block, s.range)),
            None => None,
        }
        .filter(|(c, bi, _)| *c == r.chapter && *bi == ix)
        .map(|(_, _, s)| s);
        let size = self.prefs.font_size;
        let column = div().w_full().max_w(px(self.prefs.width)).px_8();
        let el = match b.kind {
            BlockKind::Rule => column.py(px(size)).flex().justify_center().child(div().w(px(64.)).h(px(1.)).bg(t.border)),
            kind => {
                let sentences = b.sentences();
                let starts: Vec<usize> = sentences.iter().map(|s| s.start).collect();
                let weak = cx.entity().downgrade();
                let text = InteractiveText::new(
                    ("text", ix),
                    StyledText::new(b.text.clone()).with_highlights(runs(&b.styles, mark, alpha(t.secondary, 0.32))),
                )
                .on_click(sentences, move |si, _, cx| {
                    weak.update(cx, |this, cx| this.sentence_clicked(ix, si, starts[si], cx)).ok();
                });
                column
                    .pb(px(size * 0.9))
                    .when(kind == BlockKind::Heading, |d| {
                        d.pt(px(size * 1.2))
                            .pb(px(size * 1.2))
                            .text_size(px(size * 1.45))
                            .line_height(relative(1.25))
                            .font_weight(FontWeight::BOLD)
                    })
                    .when(kind == BlockKind::Quote, |d| d.pl_12().text_color(t.muted).italic())
                    .child(text)
            }
        };
        // Fonts are set per block: the list element doesn't pass text styles down to its rows.
        div()
            .id(("block", ix))
            .w_full()
            .flex()
            .justify_center()
            .font_family(self.prefs.font_family())
            .text_size(px(size))
            .line_height(relative(self.prefs.line_height))
            .text_color(t.text)
            .child(el)
            .into_any_element()
    }

    pub(crate) fn render_reader(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme.for_page();
        let r = self.reader.as_ref().unwrap();
        let ch = &r.doc.chapters[r.chapter];
        let pages = self.prefs.mode == ReadMode::Pages;

        let read_aloud = self.prefs.read_aloud;
        let top = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .h(px(56.))
            .px_3()
            .child(icon_button("r-back", icon::BACK, &t).on_click(cx.listener(|this, _, _, cx| this.close_book(cx))))
            .child(div().flex_1())
            .child(icon_button("r-prev", icon::CHEVRON_LEFT, &t).on_click(cx.listener(|this, _, _, cx| this.change_chapter(-1, cx))))
            .child(icon_button("r-next", icon::CHEVRON_RIGHT, &t).on_click(cx.listener(|this, _, _, cx| this.change_chapter(1, cx))))
            .child(icon_button("r-toc", icon::CONTENTS, &t).on_click(cx.listener(|this, _, _, cx| this.set_panel(Panel::Contents, cx))))
            // Settings > Read aloud off keeps the reader to just reading.
            .when(read_aloud, |d| {
                d.child(if r.tts {
                    // Filled and in the primary color while on, as Phosphor's active state.
                    div()
                        .id("r-tts")
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(40.))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(alpha(t.primary, 0.16))
                        .child(icon(icon::HEADPHONES_FILL, 20., t.primary))
                        .on_click(cx.listener(|this, _, _, cx| this.set_panel(Panel::ReadAloud, cx)))
                } else {
                    icon_button("r-tts", icon::HEADPHONES, &t).on_click(cx.listener(|this, _, _, cx| this.start_reading(cx)))
                })
            })
            .child(
                icon_button("r-translate", icon::TRANSLATE, &t)
                    .when(r.translation.is_some(), |b| b.bg(alpha(t.primary, 0.16)))
                    .on_click(cx.listener(|this, _, _, cx| this.set_panel(Panel::Translate, cx))),
            )
            .child(icon_button("r-type", icon::TYPE, &t).on_click(cx.listener(|this, _, _, cx| this.set_panel(Panel::Typography, cx))));

        // Under the icons: story, chapter, where in the book, and a thin progress line.
        let progress = r.progress();
        let chapter_label = if ch.title.is_empty() || ch.title == r.title { format!("Chapter {}", r.chapter + 1) } else { ch.title.clone() };
        let strip = div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_4()
                    .px_6()
                    .pb_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().font_family("PT Serif").text_size(px(17.)).font_weight(FontWeight::BOLD).truncate().child(r.title.clone()))
                            .child(div().text_size(px(13.)).text_color(t.muted).truncate().child(chapter_label)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.muted)
                            .child(format!("{} of {} · {}%", r.chapter + 1, r.doc.chapters.len(), (progress * 100.).round())),
                    ),
            )
            .child(progress_bar(progress as f32, t.primary, alpha(t.text, 0.1), 2.));

        let body = list(r.list.clone(), cx.processor(|this, ix, _, cx| this.render_block(ix, cx))).size_full();

        let zone = |id: &'static str, left: bool, cx: &mut Context<Self>| {
            let hover = alpha(t.text, 0.04);
            div()
                .id(id)
                .absolute()
                .top_0()
                .bottom_0()
                .w(relative(0.16))
                .map(|d| if left { d.left_0() } else { d.right_0() })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(icon(if left { icon::CHEVRON_LEFT } else { icon::CHEVRON_RIGHT }, 22., alpha(t.muted, 0.6)))
                .on_click(cx.listener(move |this, _, _, cx| this.page_turn(if left { -1 } else { 1 }, cx)))
        };

        let panel = r.panel;
        // The bars and the pill get out of the way when the mouse rests; they stay in place (only
        // fading), so the text never moves under the reader.
        let shown = !r.bar_hidden || panel != Panel::None;
        let tts = r.tts && read_aloud;
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg)
            .text_color(t.text)
            .on_mouse_move(cx.listener(|this, _, _, cx| this.show_bar(cx)))
            .child(div().flex().flex_col().flex_none().when(!shown, |d| d.opacity(0.)).child(top).child(strip))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .pt_6()
                    .pb(px(if tts { 88. } else { 24. }))
                    .child(body)
                    .when(pages, |d| d.child(zone("zone-l", true, cx)).child(zone("zone-r", false, cx))),
            )
            .when(tts && shown, |d| d.child(self.player_pill(&t, cx)))
            .when(panel == Panel::Speed, |d| d.child(self.speed_popover(&t, cx)))
            .when(matches!(panel, Panel::Contents | Panel::Typography | Panel::Voices | Panel::Translate | Panel::ReadAloud), |d| d.child(self.side_sheet(panel, &t, cx)))
            .children(self.translating_dialog(&t, cx))
    }

    /// Read-aloud pill, only while read-aloud is on: voice, sentence back, play/pause, sentence on,
    /// stop, speed. Wide and thin, centered at the bottom.
    fn player_pill(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let r = self.reader.as_ref().unwrap();
        let n = r.narration.as_ref();
        let paused = n.is_some_and(|n| n.paused);
        // Also while read-aloud waits for the translation.
        let preparing = n.is_some_and(|n| !n.speaking && !n.paused) || r.restart_at.is_some() || r.narrate_after.is_some();
        let speaking = n.is_some_and(|n| n.speaking && !n.paused);
        let active = n.is_some() || r.restart_at.is_some() || r.narrate_after.is_some();
        let installing = *self.installing.lock().unwrap();
        let name = tts::voice_label(self.reading_voice()).0;
        let (va, vb) = cover_colors(&name);
        let t = *t;

        let play = div()
            .id("r-play")
            .size(px(44.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(t.primary_container)
            .cursor_pointer()
            .hover(move |s| s.bg(crate::theme::mix(t.primary_container, t.on_primary_container, 0.08)))
            .map(|d| match installing {
                Some(_) => d.child(spinner("r-play-spin", 20., t.on_primary_container, &t)),
                None if preparing => d.child(spinner("r-play-spin", 20., t.on_primary_container, &t)),
                None => d.child(icon(if speaking { icon::PAUSE } else { icon::PLAY }, 22., t.on_primary_container)),
            })
            .when(installing.is_none(), |d| d.on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx))));

        let hover = alpha(t.text, 0.06);
        div().absolute().bottom(px(20.)).left_0().right_0().flex().justify_center().child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .p_1()
                .rounded_full()
                .bg(t.surface_hi)
                .shadow_lg()
                .occlude()
                .child(
                    div()
                        .id("r-voice")
                        .size(px(44.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .child(
                            div()
                                .size(px(32.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(va)
                                .text_size(px(13.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(vb)
                                .map(|d| if speaking || paused { d.child(waveform("r-wave", speaking, vb, &t)) } else { d.child(name.chars().next().unwrap_or('?').to_string()) }),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.set_panel(Panel::Voices, cx))),
                )
                .child(icon_button("r-sprev", icon::PREV, &t).when(n.is_none(), |b| b.opacity(0.38)).on_click(cx.listener(|this, _, _, cx| this.step_sentence(-1, cx))))
                .child(play)
                .child(icon_button("r-snext", icon::NEXT, &t).when(n.is_none(), |b| b.opacity(0.38)).on_click(cx.listener(|this, _, _, cx| this.step_sentence(1, cx))))
                .child(icon_button("r-stop", icon::STOP, &t).when(!active, |b| b.opacity(0.38)).on_click(cx.listener(|this, _, _, cx| this.stop_narration(cx))))
                .child(
                    div()
                        .id("r-speed")
                        .h(px(44.))
                        .px_3()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .text_size(px(14.))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{:.2}×", self.prefs.speed).replace(".00×", ".0×"))
                        .on_click(cx.listener(|this, _, _, cx| this.set_panel(Panel::Speed, cx))),
                ),
        )
    }

    /// The headphones' sheet while reading aloud: the controls bigger, speed, then the voices.
    fn read_aloud_sheet(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let r = self.reader.as_ref().unwrap();
        let n = r.narration.as_ref();
        let speaking = n.is_some_and(|n| n.speaking && !n.paused);
        let active = n.is_some() || r.restart_at.is_some() || r.narrate_after.is_some();
        let installing = *self.installing.lock().unwrap();
        let speed = self.prefs.speed;
        let weak = cx.entity().downgrade();
        let set: Rc<dyn Fn(f32, &mut Window, &mut App)> = Rc::new(move |v, _, cx| {
            weak.update(cx, |this, cx| this.set_speed(v, cx)).ok();
        });
        let t = *t;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .px_6()
            .pb_6()
            .when_some(installing, |d, pct| d.child(div().text_size(px(13.)).text_color(t.muted).child(format!("Downloading voices… {pct}%"))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(icon_button("ra-prev", icon::PREV, &t).when(n.is_none(), |b| b.opacity(0.38)).on_click(cx.listener(|this, _, _, cx| this.step_sentence(-1, cx))))
                    .child(
                        div()
                            .id("ra-play")
                            .size(px(64.))
                            .rounded(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(t.primary_container)
                            .cursor_pointer()
                            .child(icon(if speaking { icon::PAUSE } else { icon::PLAY }, 28., t.on_primary_container))
                            .when(installing.is_none(), |d| d.on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx)))),
                    )
                    .child(icon_button("ra-next", icon::NEXT, &t).when(n.is_none(), |b| b.opacity(0.38)).on_click(cx.listener(|this, _, _, cx| this.step_sentence(1, cx))))
                    .child(icon_button("ra-stop", icon::STOP, &t).when(!active, |b| b.opacity(0.38)).on_click(cx.listener(|this, _, _, cx| this.stop_narration(cx)))),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Speed"))
                    .child(div().text_color(t.primary).font_weight(FontWeight::BOLD).child(format!("{speed:.2}×"))),
            )
            .child(slider("ra-speed", speed, 0.5..2.0, 0.05, 340., &t, set))
            .child(outlined_button("ra-off", None, "Turn off read aloud", &t).on_click(cx.listener(|this, _, _, cx| this.stop_reading(cx))))
            .child(div().pt_2().font_weight(FontWeight::SEMIBOLD).child("Voice"))
            .child(div().mx(px(-24.)).child(self.voice_list(&t, cx)))
    }

    fn speed_popover(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *t;
        let speed = self.prefs.speed;
        let weak = cx.entity().downgrade();
        let set: Rc<dyn Fn(f32, &mut Window, &mut App)> = Rc::new(move |v, _, cx| {
            weak.update(cx, |this, cx| this.set_speed(v, cx)).ok();
        });
        let rise = if t.reduce_motion { 0. } else { 12. };
        // Above the pill, under its speed button.
        div().absolute().bottom(px(84.)).left_0().right_0().flex().justify_center().px_6().child(
            div().w_full().max_w(px(560.)).flex().justify_end().child(
                div()
                    .id("speed-pop")
                    .w(px(340.))
                    .p_5()
                    .rounded(px(24.))
                    .bg(t.surface_hi)
                    .flex()
                    .flex_col()
                    .gap_4()
                    .shadow_lg()
                    .occlude()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| this.set_panel(Panel::None, cx)))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(div().font_weight(FontWeight::BOLD).child("Reading speed"))
                            .child(div().text_color(t.primary).font_weight(FontWeight::BOLD).child(format!("{speed:.2}×"))),
                    )
                    .child(slider("speed", speed, 0.5..2.0, 0.05, 300., &t, set.clone()))
                    .child(segmented(
                        "speed-presets",
                        [0.8, 1.0, 1.25, 1.5]
                            .into_iter()
                            .map(|v| {
                                let set = set.clone();
                                let h: Handler = Rc::new(move |w, cx| set(v, w, cx));
                                (format!("{v}×").into(), (speed - v).abs() < 0.01, h)
                            })
                            .collect(),
                        &t,
                    ))
                    .with_animation("speed-in", Animation::new(Duration::from_millis(220)).with_easing(ease_out), move |d, p| {
                        d.opacity(p).relative().top(px(rise * (1. - p)))
                    }),
            ),
        )
    }

    fn side_sheet(&self, panel: Panel, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, body, key) = match panel {
            Panel::Contents => ("Contents", self.contents(t, cx).into_any_element(), "sheet-toc"),
            Panel::Voices => ("Voice", self.voice_list(t, cx).into_any_element(), "sheet-voice"),
            Panel::Translate => ("Translate", self.translate_list(t, cx).into_any_element(), "sheet-tr"),
            Panel::ReadAloud => ("Read aloud", self.read_aloud_sheet(t, cx).into_any_element(), "sheet-ra"),
            _ => ("Text & layout", self.typography(t, cx).into_any_element(), "sheet-type"),
        };
        let slide = if t.reduce_motion { 0. } else { 48. };
        div()
            .id("sheet")
            .absolute()
            .top(px(8.))
            .right(px(8.))
            .bottom(px(8.))
            .w(px(390.))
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
                    .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child(title))
                    .child(icon_button("sheet-x", icon::CLOSE, t).on_click(cx.listener(|this, _, _, cx| this.set_panel(Panel::None, cx)))),
            )
            .child(div().id("sheet-body").flex_1().min_h_0().overflow_y_scroll().child(body))
            .with_animation(key, Animation::new(Duration::from_millis(300)).with_easing(ease_out), move |d, p| {
                d.opacity(p).right(px(8. - slide * (1. - p)))
            })
    }

    /// Dev-only: shows the reader as if mid-narration (highlight + waveform) without audio.
    #[cfg(debug_assertions)]
    pub(crate) fn dev_fake_narration(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.reader.as_mut() else { return };
        let top = r.top_block();
        let ch = &r.doc.chapters[r.chapter];
        let map: Vec<_> = ch.blocks.iter().enumerate().skip(top).flat_map(|(bi, b)| b.sentences().into_iter().map(move |s| (bi, s))).take(40).collect();
        r.narration = Some(Narration { job: u64::MAX, chapter: r.chapter, map, current: Some(3), paused: false, speaking: true });
        r.tts = true;
        cx.notify();
    }

    /// Shown while a book is parsed: the reader's frame with breathing text lines.
    pub(crate) fn render_reader_skeleton(&self, title: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme.for_page();
        let widths = [0.42, 1., 0.97, 0.88, 1., 0.62, 0.0, 1., 0.94, 0.99, 0.71, 0.0, 0.96, 1., 0.83];
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg)
            .text_color(t.text)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .h(px(60.))
                    .relative()
                    .child(
                        div().absolute().left_3().top(px(10.)).child(
                            icon_button("open-back", icon::BACK, &t).on_click(cx.listener(|this, _, _, cx| {
                                this.opening = None;
                                cx.notify();
                            })),
                        ),
                    )
                    .child(spinner("open-spin", 18., t.primary, &t))
                    .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(format!("Opening {title}"))),
            )
            .child(
                div().flex_1().flex().justify_center().pt_10().child(
                    div().w_full().max_w(px(self.prefs.width)).px_8().flex().flex_col().gap(px(14.)).children(widths.iter().enumerate().map(|(i, w)| {
                        if *w == 0. {
                            div().h(px(18.)).into_any_element()
                        } else {
                            skeleton(("open-sk", i), relative(*w).into(), if i == 0 { 34. } else { 18. }, 6., &t)
                        }
                    })),
                ),
            )
    }

    fn contents(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let r = self.reader.as_ref().unwrap();
        let t = *t;
        div().flex().flex_col().py_2().children(r.doc.chapters.iter().enumerate().map(|(i, c)| {
            let current = i == r.chapter;
            let hover = t.surface_hi;
            div()
                .id(("toc", i))
                .flex()
                .items_center()
                .gap_3()
                .px_5()
                .py_3()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .when(current, |d| d.bg(alpha(t.primary, 0.12)))
                .child(div().w(px(28.)).text_size(px(12.)).text_color(if current { t.primary } else { t.muted }).child(format!("{}", i + 1)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.))
                        .when(current, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .line_clamp(2)
                        .child(c.title.clone()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.jump_to_chapter(i, 0, cx);
                    this.set_panel(Panel::None, cx);
                }))
        }))
    }

    /// Typography + layout controls (also used by Settings).
    pub(crate) fn typography(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *t;
        let p = &self.prefs;
        let weak = cx.entity().downgrade();
        let handler = |f: Rc<dyn Fn(&mut Fander, &mut Context<Fander>)>| -> Handler {
            let weak = weak.clone();
            Rc::new(move |_, cx| {
                let f = f.clone();
                weak.update(cx, move |this, cx| f(this, cx)).ok();
            })
        };
        let size_set: Rc<dyn Fn(f32, &mut Window, &mut App)> = {
            let weak = weak.clone();
            Rc::new(move |v, _, cx| {
                weak.update(cx, |this, cx| this.update_prefs(cx, |p| p.font_size = v)).ok();
            })
        };
        let group = |label: &'static str, content: AnyElement| div().flex().flex_col().gap_3().child(group_label(label, &t)).child(content);

        let fonts = div().grid().grid_cols(2).gap_2().children(FONTS.iter().enumerate().map(|(i, (family, label))| {
            let selected = p.font == i;
            div()
                .id(("font", i))
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .py_3()
                .rounded(px(12.))
                .border_1()
                .border_color(if selected { t.primary } else { t.border })
                .when(selected, |d| d.bg(alpha(t.primary, 0.1)))
                .cursor_pointer()
                .child(div().font_family(*family).text_size(px(26.)).child("Aa"))
                .child(div().text_size(px(12.)).text_color(t.muted).child(*label))
                .on_click(cx.listener(move |this, _, _, cx| this.update_prefs(cx, |p| p.font = i)))
        }));

        let themes = div().flex().gap_3().children(PAGE_THEMES.iter().map(|(pt, label)| {
            let (bg, fg) = self.theme.page_swatch(*pt, p);
            let selected = p.page_theme == *pt;
            let pt = *pt;
            div()
                .id(SharedString::from(format!("pt-{label}")))
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .cursor_pointer()
                .child(
                    div()
                        .size(px(48.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(bg)
                        .border_2()
                        .border_color(if selected { t.primary } else { t.border })
                        .text_color(fg)
                        .font_family("PT Serif")
                        .child("Aa"),
                )
                .child(div().text_size(px(11.)).text_color(if selected { t.text } else { t.muted }).child(*label))
                .on_click(cx.listener(move |this, _, _, cx| this.update_prefs(cx, |p| p.page_theme = pt)))
        }));

        let seg = |id: &'static str, opts: &[(&str, f32)], current: f32, apply: fn(&mut crate::theme::Prefs, f32)| {
            segmented(
                id,
                opts.iter()
                    .map(|(label, v)| {
                        let v = *v;
                        let h = handler(Rc::new(move |this: &mut Fander, cx| this.update_prefs(cx, |p| apply(p, v))));
                        (SharedString::from(label.to_string()), (current - v).abs() < 0.01, h)
                    })
                    .collect(),
                &t,
            )
        };

        div()
            .flex()
            .flex_col()
            .gap_6()
            .p_5()
            .child(group("Font", fonts.into_any_element()))
            .child(group(
                "Size",
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_size(px(12.)).child("A"))
                    .child(slider("font-size", p.font_size, 14.0..34.0, 1., 240., &t, size_set))
                    .child(div().text_size(px(20.)).child("A"))
                    .child(div().w(px(28.)).text_size(px(12.)).text_color(t.muted).child(format!("{}", p.font_size as i32)))
                    .into_any_element(),
            ))
            .child(group(
                "Line spacing",
                seg("lh", &[("Compact", 1.45), ("Comfortable", 1.65), ("Airy", 1.9)], p.line_height, |p, v| p.line_height = v)
                    .into_any_element(),
            ))
            .child(group(
                "Page width",
                seg("width", &[("Narrow", 600.), ("Medium", 720.), ("Wide", 880.)], p.width, |p, v| p.width = v).into_any_element(),
            ))
            .child(group("Page color", themes.into_any_element()))
            .child(group(
                "Layout",
                segmented(
                    "mode",
                    vec![
                        ("Scroll".into(), p.mode == ReadMode::Scroll, handler(Rc::new(|this: &mut Fander, cx| this.update_prefs(cx, |p| p.mode = ReadMode::Scroll)))),
                        ("Pages".into(), p.mode == ReadMode::Pages, handler(Rc::new(|this: &mut Fander, cx| this.update_prefs(cx, |p| p.mode = ReadMode::Pages)))),
                    ],
                    &t,
                )
                .into_any_element(),
            ))
            .when(p.mode == ReadMode::Pages, |d| {
                d.child(div().text_size(px(12.)).text_color(t.muted).child("Turn pages with ← → or by clicking the page edges."))
            })
    }

    /// Over the page while its chapter is translated (it's never shown half done): progress, and
    /// how many chapters to translate ahead so the next ones are ready when the reader gets there.
    fn translating_dialog(&self, t: &Theme, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        use crate::theme::AHEAD_CHOICES;
        let r = self.reader.as_ref()?;
        let tr = r.translation.as_ref().filter(|tr| !tr.finished)?;
        let t = *t;
        let weak = cx.entity().downgrade();
        let choices = AHEAD_CHOICES
            .iter()
            .map(|&(n, label)| {
                let weak = weak.clone();
                let h: Handler = Rc::new(move |_, cx| {
                    weak.update(cx, |this, cx| this.set_translate_ahead(n, cx)).ok();
                });
                (SharedString::from(label), self.prefs.translate_ahead == n, h)
            })
            .collect();
        let (bar, status) = match tr.total {
            0 => (progress_indeterminate("tr-ind", &t), "Getting the translator ready…".to_string()),
            total => (progress_bar(tr.done as f32 / total as f32, t.primary, t.surface_top, 6.).into_any_element(), format!("{}%", tr.done * 100 / total)),
        };
        let rise = if t.reduce_motion { 0. } else { 12. };
        Some(
            div().id("tr-scrim").absolute().inset_0().flex().items_center().justify_center().bg(alpha(t.bg, 0.6)).occlude().child(
                div()
                    .w(px(460.))
                    .p_6()
                    .rounded(px(28.))
                    .bg(t.surface_hi)
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(icon(icon::TRANSLATE, 24., t.primary))
                            .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child(format!("Translating into {}", crate::pages::languages::lang_name(tr.to)))),
                    )
                    .child(div().text_size(px(14.)).text_color(t.muted).child(format!(
                        "{}. It opens as soon as the whole chapter is ready; translation runs on this computer.",
                        r.original.chapters[tr.chapter].title
                    )))
                    .child(div().flex().flex_col().gap_2().child(bar).child(div().text_size(px(12.)).text_color(t.muted).child(status)))
                    .child(div().h(px(1.)).bg(t.border))
                    .child(group_label("Translate ahead while you read", &t))
                    .child(segmented("tr-ahead", choices, &t))
                    .child(div().text_size(px(12.)).text_color(t.muted).child("The next chapters are translated in the background, so they open instantly when you get there."))
                    .child(
                        div().flex().justify_end().child(
                            text_button("tr-cancel", None, "Show the original", &t).on_click(cx.listener(|this, _, _, cx| this.set_translation(None, cx))),
                        ),
                    )
                    .with_animation("tr-in", Animation::new(Duration::from_millis(220)).with_easing(ease_out), move |d, p| d.opacity(p).relative().top(px(rise * (1. - p)))),
            ),
        )
    }

    /// Translate sheet: the original, or one of the user's languages.
    fn translate_list(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::pages::languages::lang_name;
        let t = *t;
        let r = self.reader.as_ref().unwrap();
        let current = r.translation.as_ref().map(|tr| tr.to);
        let installing = *self.tr_installing.lock().unwrap();
        let row = |to: Option<&'static str>, title: String, desc: String, enabled: bool, cx: &mut Context<Self>| {
            let selected = current == to;
            let hover = t.surface_hi;
            div()
                .id(SharedString::from(format!("tr-{}", to.unwrap_or("orig"))))
                .flex()
                .items_center()
                .gap_3()
                .px_5()
                .py_3()
                .when(enabled, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                .when(!enabled, |d| d.opacity(0.5))
                .when(selected, |d| d.bg(alpha(t.primary, 0.12)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(div().text_size(px(12.)).text_color(t.muted).child(desc)),
                )
                .child(div().w(px(20.)).flex_none().when(selected, |d| d.child(icon(icon::CHECK, 20., t.primary))))
                .when(enabled, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        this.set_translation(to, cx);
                        this.set_panel(Panel::None, cx);
                    }))
                })
        };
        let original = match r.lang {
            Some(l) => format!("Original · {}", lang_name(l)),
            None => "Original".into(),
        };
        let mut rows = vec![row(None, original, "As the author wrote it.".into(), true, cx).into_any_element()];
        for code in self.prefs.languages.iter().filter_map(|c| translate::lang(c)).map(|l| l.code).filter(|c| Some(*c) != r.lang) {
            let possible = r.lang.is_none_or(|f| translate::can_translate(f, code));
            let desc = match installing {
                _ if !possible => format!("Not available from {} yet.", lang_name(r.lang.unwrap_or("en"))),
                Some((c, pct)) if c == code => format!("Downloading… {pct}%"),
                _ if translate::model_installed(code) => "Offline. Each chapter opens once it's fully translated.".into(),
                _ => format!("Downloads the translation first (~{} MB, once).", translate::MODEL_MB),
            };
            rows.push(row(Some(code), lang_name(code).into(), desc, possible, cx).into_any_element());
        }
        div()
            .flex()
            .flex_col()
            .pb_4()
            .child(div().px_5().pt_4().pb_2().text_size(px(12.)).text_color(t.muted).child(
                "Translation runs on this computer. Finished chapters are kept, so they open instantly next time. Add languages in Settings › Languages.",
            ))
            .children(rows)
    }

    /// Voice picker (also used by Settings).
    pub(crate) fn voice_list(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *t;
        let selected = self.prefs.voice;
        let reading = self.reader.as_ref().is_some_and(|r| r.narration.is_some());
        let row = |key: &'static str, v: i32, cx: &mut Context<Self>| {
            let (name, desc) = tts::voice_label(v);
            let (a, b) = cover_colors(&name);
            let is_sel = v == selected;
            let hover = t.surface_hi;
            div()
                .id(SharedString::from(format!("{key}-voice-{v}")))
                .flex()
                .items_center()
                .gap_3()
                .px_5()
                .py_2()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .when(is_sel, |d| d.bg(alpha(t.primary, 0.12)))
                .on_click(cx.listener(move |this, _, _, cx| this.set_voice(v, cx)))
                .child(
                    div()
                        .size(px(34.))
                        .flex_none()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(a)
                        .text_color(b)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(14.))
                        .child(name.chars().next().unwrap_or('?').to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(name))
                                .when(tts::RECOMMENDED.contains(&v), |d| d.child(badge("Top pick", t.secondary_container, t.on_secondary_container))),
                        )
                        .child(div().text_size(px(12.)).text_color(t.muted).child(desc)),
                )
                .when(!reading, |d| {
                    d.child(icon_button(SharedString::from(format!("{key}-vprev-{v}")), icon::VOLUME, &t).on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.preview_voice(v, cx);
                    })))
                })
                .child(div().w(px(20.)).flex_none().when(is_sel, |d| d.child(icon(icon::CHECK, 20., t.primary))))
        };
        let mine = |v: &i32| self.prefs.languages.iter().any(|l| l == tts::voice_language(*v));
        let recommended: Vec<i32> = tts::RECOMMENDED.into_iter().filter(mine).collect();
        let mut groups: Vec<(&'static str, Vec<i32>)> = vec![];
        // Recommended voices are listed once, at the top.
        for v in (0..tts::VOICES.len() as i32).filter(|v| !tts::RECOMMENDED.contains(v) && mine(v)) {
            let lang = tts::voice_label(v).1.split(" · ").next().unwrap_or("");
            match groups.iter_mut().find(|(l, _)| *l == lang) {
                Some((_, vs)) => vs.push(v),
                None => groups.push((lang, vec![v])),
            }
        }
        div()
            .flex()
            .flex_col()
            .pb_4()
            .child(div().px_5().pt_4().pb_2().text_size(px(12.)).text_color(t.muted).child(
                "All voices run on this computer, no internet needed. Tap the speaker to hear one. Showing your languages (Settings › Languages).",
            ))
            .when(!recommended.is_empty(), |d| d.child(div().px_5().pt_3().pb_1().child(group_label("Recommended", &t))))
            .children(recommended.into_iter().map(|v| row("rec", v, cx)))
            .children(groups.into_iter().map(|(lang, vs)| {
                div()
                    .flex()
                    .flex_col()
                    .child(div().px_5().pt_4().pb_1().child(group_label(lang.to_string(), &t)))
                    .children(vs.into_iter().map(|v| row("all", v, cx)))
            }))
    }
}
