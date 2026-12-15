//! Offline neural read-aloud: Kokoro-82M via sherpa-onnx, played with rodio.
//! The model (~130 MB download) is fetched once on first use; no server involved.

use crate::paths;
use anyhow::{Context, Result, anyhow};
use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};
use std::collections::VecDeque;
use std::io::Read;
use std::num::NonZero;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MODEL_NAME: &str = "kokoro-int8-multi-lang-v1_0";
const MODEL_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-int8-multi-lang-v1_0.tar.bz2";

/// Kokoro v1.0 speaker ids (index = sid). Prefix: a=US English, b=UK English, e=Spanish,
/// f=French, h=Hindi, i=Italian, j=Japanese, p=Portuguese (BR), z=Chinese; then f/m = female/male.
pub const VOICES: [&str; 54] = [
    "af_alloy", "af_aoede", "af_bella", "af_heart", "af_jessica", "af_kore", "af_nicole", "af_nova", "af_river",
    "af_sarah", "af_sky", "am_adam", "am_echo", "am_eric", "am_fenrir", "am_liam", "am_michael", "am_onyx",
    "am_puck", "am_santa", "bf_alice", "bf_emma", "bf_isabella", "bf_lily", "bm_daniel", "bm_fable", "bm_george",
    "bm_lewis", "ef_dora", "em_alex", "ff_siwis", "hf_alpha", "hf_beta", "hm_omega", "hm_psi", "if_sara",
    "im_nicola", "jf_alpha", "jf_gongitsune", "jf_nezumi", "jf_tebukuro", "jm_kumo", "pf_dora", "pm_alex",
    "pm_santa", "zf_xiaobei", "zf_xiaoni", "zf_xiaoxiao", "zf_xiaoyi", "zm_yunjian", "zm_yunxi", "zm_yunxia",
    "zm_yunyang", "em_santa",
];
/// af_heart: the best-rated Kokoro voice for narration.
pub const DEFAULT_VOICE: i32 = 3;

/// espeak-ng language of a voice (also picks the lexicon).
fn lang_of(voice: i32) -> &'static str {
    match VOICES.get(voice as usize).and_then(|v| v.chars().next()) {
        Some('b') => "en", // espeak-ng's British English; there is no "en-gb" voice file
        Some('e') => "es",
        Some('f') => "fr",
        Some('h') => "hi",
        Some('i') => "it",
        Some('j') => "ja",
        Some('p') => "pt-br",
        Some('z') => "zh",
        _ => "en-us",
    }
}

/// ISO 639-1 code of the language a voice speaks ("en", "es", "pt", ...).
pub fn voice_language(voice: i32) -> &'static str {
    match lang_of(voice) {
        "en-us" | "en" => "en",
        "pt-br" => "pt",
        l => l,
    }
}

pub fn model_dir() -> PathBuf {
    paths::models_dir().join(MODEL_NAME)
}

pub fn model_installed() -> bool {
    let d = model_dir();
    ["model.int8.onnx", "voices.bin", "tokens.txt", "espeak-ng-data"].iter().all(|f| d.join(f).exists())
}

/// Bytes used by the installed model (0 if not installed).
pub fn model_size() -> u64 {
    fn walk(p: &std::path::Path) -> u64 {
        std::fs::read_dir(p).map_or(0, |rd| {
            rd.flatten()
                .map(|e| match e.metadata() {
                    Ok(m) if m.is_dir() => walk(&e.path()),
                    Ok(m) => m.len(),
                    Err(_) => 0,
                })
                .sum()
        })
    }
    walk(&model_dir())
}

pub fn remove_model() -> Result<()> {
    if model_dir().exists() {
        std::fs::remove_dir_all(model_dir())?;
    }
    Ok(())
}

/// Human name and description for a voice id, e.g. ("Heart", "American English · Female").
pub fn voice_label(voice: i32) -> (String, &'static str) {
    let id = VOICES.get(voice as usize).copied().unwrap_or("af_heart");
    let mut name = id[3..].to_string();
    if let Some(f) = name.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    let desc = match &id[..2] {
        "af" => "American English · Female",
        "am" => "American English · Male",
        "bf" => "British English · Female",
        "bm" => "British English · Male",
        "ef" => "Spanish · Female",
        "em" => "Spanish · Male",
        "ff" => "French · Female",
        "hf" => "Hindi · Female",
        "hm" => "Hindi · Male",
        "if" => "Italian · Female",
        "im" => "Italian · Male",
        "jf" => "Japanese · Female",
        "jm" => "Japanese · Male",
        "pf" => "Portuguese · Female",
        "pm" => "Portuguese · Male",
        "zf" => "Chinese · Female",
        "zm" => "Chinese · Male",
        _ => "",
    };
    (name, desc)
}

/// Voices rated best for long-form narration.
pub const RECOMMENDED: [i32; 4] = [3, 2, 6, 21];

/// Downloads and unpacks the model, streaming (no temp archive on disk).
/// `progress(done_bytes, total_bytes)`; total is 0 if unknown.
pub fn install_model(progress: impl Fn(u64, u64)) -> Result<()> {
    let resp = ureq::get(MODEL_URL).call().context("downloading voice model")?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(0);
    let reader = Progress { inner: resp.into_body().into_reader(), done: 0, total, cb: progress };
    let staging = paths::models_dir().join(".staging");
    let _ = std::fs::remove_dir_all(&staging);
    tar::Archive::new(bzip2::read::BzDecoder::new(reader)).unpack(&staging).context("unpacking voice model")?;
    let _ = std::fs::remove_dir_all(model_dir());
    std::fs::rename(staging.join(MODEL_NAME), model_dir())?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

pub(crate) struct Progress<R, F> {
    pub(crate) inner: R,
    pub(crate) done: u64,
    pub(crate) total: u64,
    pub(crate) cb: F,
}

impl<R: Read, F: Fn(u64, u64)> Read for Progress<R, F> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.done += n as u64;
        (self.cb)(self.done, self.total);
        Ok(n)
    }
}

fn create_engine(lang: &str) -> Result<OfflineTts> {
    let d = model_dir();
    let p = |f: &str| Some(d.join(f).to_string_lossy().into_owned());
    // English uses the lexicon (better than espeak for common words); every word it lacks
    // (names, numbers, rare words) and all other languages go through espeak-ng.
    let lexicon = match lang {
        "en-us" => p("lexicon-us-en.txt"),
        "en" => p("lexicon-gb-en.txt"),
        "zh" => Some(format!("{},{}", p("lexicon-us-en.txt").unwrap(), p("lexicon-zh.txt").unwrap())),
        _ => None,
    };
    // One thread each: speed comes from generating `IN_FLIGHT` pieces at once, not from threads.
    let threads = 1;
    let config = OfflineTtsConfig {
        model: OfflineTtsModelConfig {
            kokoro: OfflineTtsKokoroModelConfig {
                model: p("model.int8.onnx"),
                voices: p("voices.bin"),
                tokens: p("tokens.txt"),
                lexicon,
                data_dir: p("espeak-ng-data"),
                dict_dir: p("dict"),
                lang: Some(lang.into()),
                ..Default::default()
            },
            num_threads: threads,
            ..Default::default()
        },
        max_num_sentences: 1,
        ..Default::default()
    };
    OfflineTts::create(&config).ok_or_else(|| anyhow!("could not load voice model from {}", d.display()))
}

/// Synthesizes one piece of text to mono f32 samples. Mostly for tests and tools.
pub fn synthesize(text: &str, voice: i32, speed: f32) -> Result<(Vec<f32>, u32)> {
    let tts = create_engine(lang_of(voice))?;
    let audio = generate(&tts, text, voice, speed)?;
    Ok((audio, tts.sample_rate() as u32))
}

fn generate(tts: &OfflineTts, text: &str, voice: i32, speed: f32) -> Result<Vec<f32>> {
    let cfg = GenerationConfig { sid: voice, speed, ..Default::default() };
    let audio = tts
        .generate_with_config(text, &cfg, None::<fn(&[f32], f32) -> bool>)
        .ok_or_else(|| anyhow!("speech generation failed"))?;
    Ok(audio.samples().to_vec())
}

#[derive(Debug, Clone, Default)]
pub struct SpeakState {
    /// Id returned by the `speak` call this state belongs to. Ignore states from older runs.
    pub job: u64,
    /// Index (into the items passed to `speak`) currently audible.
    pub playing: Option<usize>,
    pub paused: bool,
    /// Set when the last item finished playing.
    pub finished: bool,
    pub error: Option<String>,
}

enum Cmd {
    /// Load the model for this voice now, so the first Play starts fast.
    Warm(i32),
    Speak { id: u64, items: Vec<String>, voice: i32, speed: f32 },
    Pause(bool),
    Stop,
    /// Stop and free the voice model (hundreds of MB while loaded); the next run loads it again.
    Unload,
}

/// Background narrator. Generates a few sentences ahead of playback so there are no gaps.
/// The UI polls `state()` to highlight the current sentence.
pub struct Speaker {
    tx: Sender<Cmd>,
    state: Arc<Mutex<SpeakState>>,
    next_job: std::sync::atomic::AtomicU64,
}

impl Default for Speaker {
    fn default() -> Self {
        Self::new()
    }
}

impl Speaker {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(SpeakState::default()));
        let st = state.clone();
        std::thread::Builder::new()
            .name("fander-tts".into())
            .spawn(move || {
                if let Err(e) = worker(rx, &st) {
                    st.lock().unwrap().error = Some(format!("{e:#}"));
                }
            })
            .expect("spawn tts thread");
        Self { tx, state, next_job: 1.into() }
    }

    /// Replaces whatever is playing with `items`, spoken in order.
    /// Returns the run id that `state().job` will carry for this run.
    pub fn speak(&self, items: Vec<String>, voice: i32, speed: f32) -> u64 {
        let id = self.new_job();
        let _ = self.tx.send(Cmd::Speak { id, items, voice, speed });
        id
    }

    /// Bumps the run id so updates from the old run are discarded from now on.
    fn new_job(&self) -> u64 {
        let id = self.next_job.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        *self.state.lock().unwrap() = SpeakState { job: id, ..Default::default() };
        id
    }

    /// Preloads the voice model in the background (call when a book opens).
    pub fn warm_up(&self, voice: i32) {
        if model_installed() {
            let _ = self.tx.send(Cmd::Warm(voice));
        }
    }

    pub fn set_paused(&self, paused: bool) {
        let _ = self.tx.send(Cmd::Pause(paused));
    }

    pub fn stop(&self) {
        self.new_job();
        let _ = self.tx.send(Cmd::Stop);
    }

    /// Stops and frees the voice model. For phones, where keeping it loaded after the
    /// reader closes holds ~400 MB; `warm_up` or the next `speak` loads it again.
    pub fn unload(&self) {
        self.new_job();
        let _ = self.tx.send(Cmd::Unload);
    }

    pub fn state(&self) -> SpeakState {
        self.state.lock().unwrap().clone()
    }
}

struct Job {
    id: u64,
    items: Vec<String>,
    voice: i32,
    speed: f32,
    next: usize,
    /// Item index of each buffer queued in the player, oldest first.
    queued: VecDeque<usize>,
    /// Pieces being generated, in item order; appended to the player as the front one finishes.
    pending: VecDeque<(usize, std::thread::JoinHandle<Result<Vec<f32>>>)>,
    /// Items that produced audio, and the last generation error. A run where nothing could be
    /// voiced reports that error instead of "finished" (which would skip to the next chapter).
    voiced: usize,
    last_err: Option<String>,
}

/// Generation runs flat out until `AHEAD` pieces are ready; at normal priority that starved the UI
/// on phones (stutter, slow unlock) for the first minutes of reading aloud. Nice 10 lets the UI win.
fn lower_priority() {
    // On Linux and Android setpriority with who=0 applies to the calling thread only.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

/// Pieces kept ready or generating ahead of playback.
const AHEAD: usize = 6;
/// Pieces generated at once. One generation runs at or below real time on a phone or a busy
/// desktop (so playback stalled at every piece break, mostly commas); four in parallel on the
/// shared model cut the stalls from 15 s to ~4 s in 21 s of speech on a busy laptop.
const IN_FLIGHT: usize = 4;

fn worker(rx: Receiver<Cmd>, state: &Mutex<SpeakState>) -> Result<()> {
    let mut sink = rodio::DeviceSinkBuilder::open_default_sink().context("no audio output device")?;
    sink.log_on_drop(false);
    let player = rodio::Player::connect_new(sink.mixer());
    let mut engine: Option<(&str, Arc<OfflineTts>)> = None;
    let mut job: Option<Job> = None;

    loop {
        let cmd = match &job {
            None => match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return Ok(()),
            },
            Some(_) => match rx.recv_timeout(Duration::from_millis(30)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            },
        };
        match cmd {
            Some(Cmd::Warm(voice)) => {
                if let Err(e) = ensure_engine(&mut engine, voice) {
                    state.lock().unwrap().error = Some(format!("{e:#}"));
                }
            }
            Some(Cmd::Speak { id, items, voice, speed }) => {
                player.clear();
                player.play();
                job = Some(Job { id, items, voice, speed, next: 0, queued: VecDeque::new(), pending: VecDeque::new(), voiced: 0, last_err: None });
            }
            Some(Cmd::Pause(p)) => {
                if p { player.pause() } else { player.play() }
                state.lock().unwrap().paused = p;
            }
            Some(Cmd::Stop) => {
                player.clear();
                job = None;
            }
            Some(Cmd::Unload) => {
                player.clear();
                job = None;
                engine = None;
            }
            None => {}
        }
        let Some(j) = job.as_mut() else { continue };

        // Which queued buffer is audible now: the player drops finished ones from its queue.
        let in_player = player.len();
        while j.queued.len() > in_player {
            j.queued.pop_front();
        }
        let mine = |s: &SpeakState| s.job == j.id;
        {
            let mut s = state.lock().unwrap();
            if mine(&s) {
                s.playing = j.queued.front().copied();
            }
        }

        let mut failed = false;
        // Until the first piece plays only two generate, so it isn't slowed by the rest.
        let limit = if j.voiced == 0 { 2 } else { IN_FLIGHT };
        while j.pending.len() < limit && j.queued.len() + j.pending.len() < AHEAD && j.next < j.items.len() {
            let tts = match ensure_engine(&mut engine, j.voice) {
                Ok(t) => t.clone(),
                Err(e) => {
                    let mut s = state.lock().unwrap();
                    if s.job == j.id {
                        s.error = Some(format!("{e:#}"));
                    }
                    failed = true;
                    break;
                }
            };
            let (text, voice, speed) = (j.items[j.next].clone(), j.voice, j.speed);
            j.pending.push_back((j.next, std::thread::spawn(move || {
                lower_priority();
                generate(&tts, &text, voice, speed)
            })));
            j.next += 1;
        }
        if failed {
            job = None;
            continue;
        }
        while j.pending.front().is_some_and(|(_, h)| h.is_finished()) {
            let (i, h) = j.pending.pop_front().unwrap();
            match h.join().unwrap_or_else(|_| Err(anyhow!("speech generation crashed"))) {
                Ok(samples) if !samples.is_empty() => {
                    let rate = NonZero::new(engine.as_ref().map_or(24000, |(_, t)| t.sample_rate()) as u32).unwrap();
                    player.append(rodio::buffer::SamplesBuffer::new(NonZero::new(1).unwrap(), rate, samples));
                    j.queued.push_back(i);
                    j.voiced += 1;
                }
                // A sentence the model can't voice is skipped; narration goes on.
                Ok(_) => j.last_err = Some("the voice produced no audio".into()),
                Err(e) => j.last_err = Some(format!("{e:#}")),
            }
        }
        if j.queued.is_empty() && j.pending.is_empty() && j.next >= j.items.len() {
            let mut s = state.lock().unwrap();
            if s.job == j.id {
                s.playing = None;
                match (j.voiced, j.last_err.take()) {
                    (0, Some(e)) => s.error = Some(e),
                    _ => s.finished = true,
                }
            }
            job = None;
        }
    }
}

fn ensure_engine<'a>(engine: &'a mut Option<(&'static str, Arc<OfflineTts>)>, voice: i32) -> Result<&'a Arc<OfflineTts>> {
    let lang = lang_of(voice);
    if engine.as_ref().is_none_or(|(l, _)| *l != lang) {
        drop(engine.take()); // free the old model before loading another
        *engine = Some((lang, Arc::new(create_engine(lang)?)));
    }
    Ok(&engine.as_ref().unwrap().1)
}

/// Longest piece handed to the model at once, in bytes (~4 s of audio). Generation runs at about
/// real time on a CPU and the worker only hears pause/skip/stop between pieces, so long sentences
/// are cut into even slices: sound starts sooner and controls stay responsive.
const MAX_PIECE: usize = 110;

/// How a sentence is fed to the voice: the first one of a run starts with a short clause
/// (`quick_start_split`), and any piece over `MAX_PIECE` is cut into even slices at clause breaks.
/// Returns byte ranges into `s`, in order.
pub fn speech_pieces(s: &str, first: bool) -> Vec<std::ops::Range<usize>> {
    let base = if first { quick_start_split(s) } else { vec![0..s.len()] };
    base.into_iter().flat_map(|r| even_slices(&s[r.clone()]).into_iter().map(move |p| r.start + p.start..r.start + p.end)).collect()
}

/// Cuts `s` into about-equal slices no longer than `MAX_PIECE` where clause breaks allow.
fn even_slices(s: &str) -> Vec<std::ops::Range<usize>> {
    const MIN: usize = 24;
    let n = s.len().div_ceil(MAX_PIECE);
    if n <= 1 {
        return vec![0..s.len()];
    }
    let breaks: Vec<usize> = s.match_indices([',', ';', ':', '—']).map(|(i, m)| i + m.len()).filter(|&e| s[e..].starts_with(' ')).collect();
    let mut out = vec![];
    let mut start = 0;
    for k in 1..n {
        let target = s.len() * k / n;
        let cut = breaks.iter().copied().filter(|&e| e >= start + MIN && s.len() - e >= MIN).min_by_key(|&e| e.abs_diff(target));
        if let Some(end) = cut {
            out.push(start..end);
            start = end + 1;
        }
    }
    out.push(start..s.len());
    out
}

/// Splits a long sentence once at its first clause break (", ; : —") so the first
/// audio can be generated and start playing sooner. Returns byte ranges into `s`.
pub fn quick_start_split(s: &str) -> Vec<std::ops::Range<usize>> {
    const MIN: usize = 24;
    if s.len() < MIN * 3 {
        return vec![0..s.len()];
    }
    let cut = s
        .match_indices([',', ';', ':', '—'])
        .map(|(i, m)| i + m.len())
        .find(|&end| end >= MIN && s.len() - end >= MIN && s[end..].starts_with(' '));
    match cut {
        Some(end) => vec![0..end, end + 1..s.len()],
        None => vec![0..s.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_langs() {
        assert_eq!(VOICES[DEFAULT_VOICE as usize], "af_heart");
        assert_eq!(voice_label(3), ("Heart".to_string(), "American English · Female"));
        assert_eq!(voice_label(53).0, "Santa");
        assert_eq!(voice_label(28).1, "Spanish · Female");
        assert_eq!(lang_of(24), "en");
        assert_eq!(lang_of(28), "es");
        assert_eq!(lang_of(53), "es");
        assert_eq!(lang_of(999), "en-us");
        assert_eq!((voice_language(21), voice_language(42), voice_language(30)), ("en", "pt", "fr"));
    }

    #[test]
    fn splits_long_first_sentence() {
        let s = "He walked into the room slowly, and the whole Great Hall went quiet as everyone turned to stare.";
        let parts: Vec<_> = quick_start_split(s).into_iter().map(|r| &s[r]).collect();
        assert_eq!(parts, ["He walked into the room slowly,", "and the whole Great Hall went quiet as everyone turned to stare."]);
        assert_eq!(quick_start_split("Short, sentence."), [0..16]);
        let no_break = "a".repeat(100);
        assert_eq!(quick_start_split(&no_break), [0..100]);
        let early = "Yes, he said that the whole Great Hall went quiet as everyone turned to stare at them.";
        assert_eq!(quick_start_split(early).len(), 1, "no split before MIN bytes");
    }

    #[test]
    fn slices_long_sentences_evenly() {
        let s = "Harry had spent the morning in the library, reading about charms, transfiguration and potions; then he went down to the Great Hall, where the others were already eating, and sat next to Hermione, who was still reading.";
        let pieces = speech_pieces(s, false);
        assert!(pieces.len() >= 2, "{pieces:?}");
        let words: Vec<_> = pieces.iter().map(|r| &s[r.clone()]).collect();
        assert_eq!(words.join(" "), s, "slices cover the sentence, splitting only at a space");
        assert!(pieces.iter().all(|r| r.len() <= 110 + 40), "{words:?}");
        assert_eq!(speech_pieces("Short, sentence.", true), [0..16]);
        let no_break = "a".repeat(300);
        assert_eq!(speech_pieces(&no_break, false), [0..300], "no clause break: one piece");
        assert_eq!(speech_pieces(s, true).first().map(|r| &s[r.clone()]), Some("Harry had spent the morning in the library,"));
    }

    /// Needs the model installed; run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn synthesizes_speech() {
        let (samples, rate) = synthesize("Hello there, reader.", DEFAULT_VOICE, 1.0).unwrap();
        assert_eq!(rate, 24000);
        assert!(samples.len() > rate as usize / 2, "at least half a second of audio");
    }

    /// Words missing from the lexicon (names, digits, rare words) must still be spoken.
    #[test]
    #[ignore]
    fn speaks_words_outside_lexicon() {
        let secs = |t: &str, v: i32| {
            let (s, r) = synthesize(t, v, 1.0).unwrap();
            s.len() as f32 / r as f32
        };
        assert!(secs("Uzumaki", DEFAULT_VOICE) > 0.4, "name alone is voiced");
        assert!(secs("1", DEFAULT_VOICE) > 0.2, "digit is voiced");
        let full = secs("Naruto Uzumaki envisioned 1 future.", DEFAULT_VOICE);
        let short = secs("future.", DEFAULT_VOICE);
        assert!(full > short + 1.5, "names and numbers add audio: {full} vs {short}");
        assert!(secs("Hola, ¿cómo estás? Me llamo Dora.", 28) > 1.0, "Spanish voice works");
    }

    /// One voice per language must produce audio (a wrong espeak-ng voice name fails every sentence).
    #[test]
    #[ignore]
    fn every_language_speaks() {
        let samples = [
            (3, "Harry was still trying to process everything."),
            (21, "Harry was still trying to process everything."),
            (28, "Hola, ¿cómo estás? Me llamo Dora."),
            (30, "Bonjour, je m'appelle Siwis."),
            (31, "नमस्ते, आप कैसे हैं?"),
            (35, "Ciao, come stai oggi?"),
            (37, "こんにちは、お元気ですか。"),
            (42, "Olá, como você está?"),
            (45, "你好，今天天气很好。"),
        ];
        for (v, text) in samples {
            let r = synthesize(text, v, 1.0);
            assert!(r.as_ref().is_ok_and(|(s, rate)| s.len() > *rate as usize / 2), "voice {} ({}) failed: {:?}", v, VOICES[v as usize], r.err());
        }
    }

    /// The worker generates `IN_FLIGHT` pieces at once on one model; espeak (names, numbers,
    /// non-English) must give the same audio in parallel as alone.
    #[test]
    #[ignore]
    fn parallel_generation_matches_sequential() {
        for (lang, v, texts) in [
            ("en-us", 3, ["Naruto Uzumaki envisioned 1 future,", "and Sasuke Uchiha said 42 things,", "while Kakashi read quietly,", "then left."]),
            ("es", 28, ["Hola, ¿cómo estás?", "Me llamo Dora,", "y vivo en Madrid.", "Adiós."]),
        ] {
            let tts = create_engine(lang).unwrap();
            let seq: Vec<_> = texts.iter().map(|t| generate(&tts, t, v, 1.0).unwrap().len()).collect();
            let par: Vec<_> = std::thread::scope(|sc| texts.map(|t| sc.spawn(|| generate(&tts, t, v, 1.0).unwrap().len())).map(|h| h.join().unwrap()).to_vec());
            // The int8 model's lengths wobble a few samples run to run; garbled phonemes would be far off.
            assert!(seq.iter().zip(&par).all(|(a, b)| a.abs_diff(*b) * 50 < *a), "{lang}: {seq:?} vs {par:?}");
        }
    }
}
