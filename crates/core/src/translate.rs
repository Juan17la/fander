//! Offline translation: Opus-MT (Marian) models run in pure Rust with candle, so the same code
//! works on desktop and Android. One model per target language, downloaded on demand. Like
//! read-aloud, a chapter is translated block by block in the background and the UI polls
//! `Translator::state()`, so the first paragraphs show up while the rest are still coming.

use crate::paths;
use crate::tts::Progress;
use anyhow::{Context, Result, anyhow, bail};
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use crate::marian::{Config, MTModel};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use tokenizers::Tokenizer;
use unicode_segmentation::UnicodeSegmentation;

/// A language you can read and listen in.
pub struct Lang {
    pub code: &'static str,
    /// Its own name for itself (what a speaker of it looks for in a list).
    pub name: &'static str,
    /// Kokoro voice used when the reader's voice speaks another language.
    pub voice: i32,
    /// Opus-MT model that translates *into* this language, and the source languages it reads.
    repo: &'static str,
    /// Pinned commits: Helsinki-NLP's safetensors conversion (by Hugging Face's SFconvertbot; the
    /// main branch has only the old pickle format candle can't read) and Xenova's tokenizer.
    weights_rev: &'static str,
    tokenizer_rev: &'static str,
    from: &'static [&'static str],
    /// Target-language token that multi-target models need in front of every input.
    prefix: &'static str,
}

/// shortcut: English, Spanish, Portuguese and French only (the user's priorities, all voiced by
/// Kokoro). Add a row (plus its voices in `tts`) to offer another language.
pub const LANGS: [Lang; 4] = [
    Lang {
        code: "en",
        name: "English",
        voice: 3,
        repo: "ROMANCE-en",
        weights_rev: "362fc13db55d61b97147439308fd5278e72c274b",
        tokenizer_rev: "f60feaabe8bb435a5871e7702b25f53a01e770f8",
        from: &["es", "pt", "fr"],
        prefix: "",
    },
    Lang {
        code: "es",
        name: "Español",
        voice: 28,
        repo: "en-es",
        weights_rev: "8a8ff40364ed947066045b4f2504f58f029c7040",
        tokenizer_rev: "4b002a4c7edd54a7ced58877258b87f7efd3f892",
        from: &["en"],
        prefix: "",
    },
    Lang {
        code: "pt",
        name: "Português",
        voice: 42,
        repo: "en-ROMANCE",
        weights_rev: "1c8f419da78f508779d38dfd512f314a15c825f6",
        tokenizer_rev: "9d2ba69ac80c8e8453c3d9a1e2323a0e7b8ca3cd",
        from: &["en"],
        prefix: ">>pt_br<<",
    },
    Lang {
        code: "fr",
        name: "Français",
        voice: 30,
        repo: "en-fr",
        weights_rev: "aca69acf54f699c9f5b217f02c30dea009311638",
        tokenizer_rev: "28726206f80896b90035bd99cccd5cc1e151f916",
        from: &["en"],
        prefix: "",
    },
];

pub fn lang(code: &str) -> Option<&'static Lang> {
    LANGS.iter().find(|l| l.code == code)
}

/// The voice to read `lang` with: `preferred` if it speaks that language, else the language's default.
pub fn voice_for(lang: &str, preferred: i32) -> i32 {
    match self::lang(lang) {
        Some(l) if crate::tts::voice_language(preferred) != lang => l.voice,
        _ => preferred,
    }
}

/// Whether a story in `from` can be translated into `to` (each model reads only some languages).
pub fn can_translate(from: &str, to: &str) -> bool {
    lang(to).is_some_and(|l| l.from.contains(&from))
}

/// Model download size, for the UI ("~300 MB").
pub const MODEL_MB: u64 = 300;

pub fn model_dir(to: &str) -> PathBuf {
    paths::models_dir().join(format!("opus-mt-{}", lang(to).map_or(to, |l| l.repo)))
}

const FILES: [&str; 3] = ["config.json", "tokenizer.json", "model.safetensors"];

pub fn model_installed(to: &str) -> bool {
    lang(to).is_some() && FILES.iter().all(|f| model_dir(to).join(f).exists())
}

/// Bytes used by the installed model for `to` (0 if not installed).
pub fn model_size(to: &str) -> u64 {
    FILES.iter().filter_map(|f| std::fs::metadata(model_dir(to).join(f)).ok()).map(|m| m.len()).sum()
}

pub fn remove_model(to: &str) -> Result<()> {
    if model_dir(to).exists() {
        std::fs::remove_dir_all(model_dir(to))?;
    }
    Ok(())
}

/// Downloads the model that translates into `to`. Weights and config come from Helsinki-NLP;
/// the tokenizer from Xenova's conversion of the same model (Helsinki ships only SentencePiece files).
/// `progress(done_bytes, total_bytes)` tracks the weights, which are nearly all of it.
pub fn install_model(to: &str, progress: impl Fn(u64, u64)) -> Result<()> {
    let l = lang(to).ok_or_else(|| anyhow!("no translation model for {to}"))?;
    let staging = paths::models_dir().join(format!(".staging-{to}"));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    for f in FILES {
        let (org, rev) = if f == "tokenizer.json" { ("Xenova", l.tokenizer_rev) } else { ("Helsinki-NLP", l.weights_rev) };
        let url = format!("https://huggingface.co/{org}/opus-mt-{}/resolve/{rev}/{f}", l.repo);
        let resp = ureq::get(&url).call().with_context(|| format!("downloading {f}"))?;
        let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(0);
        let quiet = f != "model.safetensors";
        let mut reader = Progress { inner: resp.into_body().into_reader(), done: 0, total, cb: |d, t| if !quiet { progress(d, t) } };
        let mut out = std::fs::File::create(staging.join(f))?;
        std::io::copy(&mut reader, &mut out).with_context(|| format!("saving {f}"))?;
    }
    let _ = std::fs::remove_dir_all(model_dir(to));
    std::fs::rename(&staging, model_dir(to))?;
    Ok(())
}

/// Guesses which of `LANGS` a text is in from its most common little words. Needs a few
/// sentences to be reliable; returns None when nothing matches (e.g. no Latin text).
pub fn detect(text: &str) -> Option<&'static str> {
    const WORDS: [(&str, &[&str]); 4] = [
        ("en", &["the", "and", "was", "he", "she", "you", "that", "it", "his", "her", "of", "to", "with", "is"]),
        ("es", &["el", "los", "las", "y", "pero", "por", "una", "su", "del", "está", "muy", "lo", "como", "yo"]),
        ("pt", &["não", "uma", "você", "os", "ele", "ela", "mas", "muito", "é", "com", "do", "da", "eu", "isso"]),
        ("fr", &["le", "les", "et", "est", "il", "elle", "pas", "je", "vous", "des", "une", "dans", "qui", "au"]),
    ];
    let mut score = [0usize; 4];
    for w in text.unicode_words().take(2000) {
        let w = w.to_lowercase();
        for (i, (_, list)) in WORDS.iter().enumerate() {
            score[i] += list.contains(&w.as_str()) as usize;
        }
    }
    let (best, &n) = score.iter().enumerate().max_by_key(|(_, n)| **n)?;
    (n > 0).then_some(WORDS[best].0)
}

/// Makes candle run every op on the calling thread. Splitting one sentence's small matrices over
/// threads gains nothing (measured: 1 thread ≈ 4 threads per sentence); translating several
/// sentences at once, one per thread, does (`Engine::translate_all`). Call at startup, before
/// other threads run; an existing RAYON_NUM_THREADS wins.
pub fn init_threads() {
    if std::env::var_os("RAYON_NUM_THREADS").is_none() {
        // SAFETY: called first thing at startup, before any thread of ours reads the environment.
        unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    }
}

/// Sentences translated at once: all cores but two (the UI and the voice keep theirs), at most 6.
fn workers() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2)).clamp(1, 6)
}

/// A loaded model translating into one language.
pub struct Engine {
    to: &'static str,
    prefix: Option<u32>,
    /// Weights are shared between copies; each worker thread decodes with its own copy.
    model: MTModel,
    tok: Tokenizer,
    cfg: Config,
    /// Added to the logits: -inf for the pad token, which is never output.
    no_pad: Tensor,
}

/// Sentences decoded together at most. Each step reads the whole model once for all of them,
/// and reading the weights (not the math) is what bounds speed on a CPU.
const MAX_BATCH: usize = 16;

impl Engine {
    pub fn load(to: &str) -> Result<Self> {
        let l = lang(to).ok_or_else(|| anyhow!("no translation model for {to}"))?;
        if !model_installed(to) {
            bail!("the {} translation model is not downloaded", l.name);
        }
        let d = model_dir(to);
        let mut cfg: serde_json::Value = serde_json::from_slice(&std::fs::read(d.join("config.json"))?).context("reading model config")?;
        // Older configs (the ROMANCE models) omit this; transformers' default is true.
        cfg.as_object_mut().context("model config")?.entry("share_encoder_decoder_embeddings").or_insert(true.into());
        let cfg: Config = serde_json::from_value(cfg).context("reading model config")?;
        let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(d.join("tokenizer.json"))?).context("reading tokenizer")?;
        // Xenova's files carry an empty "Precompiled" normalizer (a no-op) that tokenizers panics on.
        if json["normalizer"]["precompiled_charsmap"].is_null() {
            json["normalizer"] = serde_json::Value::Null;
        }
        let tok = Tokenizer::from_bytes(serde_json::to_vec(&json)?).map_err(|e| anyhow!("loading tokenizer: {e}"))?;
        // SAFETY: the file is ours and not modified while mapped.
        let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[d.join("model.safetensors")], DType::F32, &Device::Cpu)? };
        let model = MTModel::new(&cfg, vb).context("loading translation model")?;
        // The tag is one vocabulary entry; encoding it as text would split it into pieces.
        let prefix = (!l.prefix.is_empty()).then(|| tok.token_to_id(l.prefix).ok_or_else(|| anyhow!("model lacks {}", l.prefix))).transpose()?;
        let mut no_pad = vec![0f32; cfg.decoder_vocab_size.unwrap_or(cfg.vocab_size)];
        no_pad[cfg.pad_token_id as usize] = f32::NEG_INFINITY;
        let no_pad = Tensor::new(no_pad, &Device::Cpu)?;
        Ok(Self { to: l.code, prefix, model, tok, cfg, no_pad })
    }

    /// Translates any length of text (for tests and tools; the reader goes through `Translator`).
    pub fn translate(&self, text: &str) -> Result<String> {
        let plan = Plan::new(&[text.to_string()]);
        let out = Mutex::new(vec![String::new(); plan.sentences.len()]);
        self.translate_all(&plan.sentences, &vec![false; plan.sentences.len()], workers(), &|| false, &|i, t| out.lock().unwrap()[i] = t)?;
        Ok(plan.assemble(&out.into_inner().unwrap()).remove(0))
    }

    /// Translates every sentence not yet `skip`ped on `workers` threads, calling `done(index, text)`
    /// as each finishes. Returns false if `stop()` said to stop (checked between batches).
    fn translate_all(
        &self,
        sentences: &[String],
        skip: &[bool],
        workers: usize,
        stop: &(dyn Fn() -> bool + Sync),
        done: &(dyn Fn(usize, String) + Sync),
    ) -> Result<bool> {
        // Batch sentences of exactly the same token length: no padding, so results are exact
        // (candle's Marian has no attention mask).
        let mut by_len: std::collections::BTreeMap<usize, Vec<(usize, Vec<u32>)>> = Default::default();
        for i in (0..sentences.len()).filter(|&i| !skip[i]) {
            let s = &sentences[i];
            if !s.chars().any(char::is_alphabetic) {
                done(i, s.clone());
                continue;
            }
            let enc = self.tok.encode(s.as_str(), true).map_err(|e| anyhow!("{e}"))?;
            let mut ids: Vec<u32> = self.prefix.into_iter().chain(enc.get_ids().iter().copied()).collect();
            if ids.last() != Some(&self.cfg.eos_token_id) {
                ids.push(self.cfg.eos_token_id);
            }
            ids.truncate(self.cfg.max_position_embeddings);
            by_len.entry(ids.len()).or_default().push((i, ids));
        }
        // Longest first, so the slow batches don't all land at the end.
        let batches: Vec<Vec<(usize, Vec<u32>)>> = by_len.into_values().rev().flat_map(|g| g.chunks(MAX_BATCH).map(<[_]>::to_vec).collect::<Vec<_>>()).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..workers.min(batches.len()).max(1))
                .map(|_| {
                    s.spawn(|| -> Result<bool> {
                        let mut model = self.model.clone();
                        loop {
                            if stop() {
                                return Ok(false);
                            }
                            let Some(batch) = batches.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { return Ok(true) };
                            for ((i, _), text) in batch.iter().zip(self.translate_batch(&mut model, batch)?) {
                                done(*i, text);
                            }
                        }
                    })
                })
                .collect();
            handles.into_iter().try_fold(true, |all, h| Ok(h.join().map_err(|_| anyhow!("translation thread panicked"))?? && all))
        })
    }

    /// Greedy-decodes sentences whose token ids all have the same length, together.
    /// One sentence per input: given several at once, Marian often drops all but the first.
    fn translate_batch(&self, model: &mut MTModel, batch: &[(usize, Vec<u32>)]) -> Result<Vec<String>> {
        let (b, n) = (batch.len(), batch[0].1.len());
        model.reset_kv_cache();
        let input = Tensor::new(batch.iter().flat_map(|(_, ids)| ids.iter().copied()).collect::<Vec<u32>>(), &Device::Cpu)?.reshape((b, n))?;
        let encoded = model.encoder().forward(&input, 0)?;
        let mut out = vec![vec![]; b];
        let mut finished = vec![false; b];
        let mut last = vec![self.cfg.decoder_start_token_id; b];
        for step in 0..(n * 2 + 16).min(self.cfg.max_position_embeddings) {
            let input = Tensor::new(last.as_slice(), &Device::Cpu)?.reshape((b, 1))?;
            let logits = model.decode(&input, &encoded, step)?.squeeze(1)?.broadcast_add(&self.no_pad)?;
            last = logits.argmax(candle_core::D::Minus1)?.to_vec1::<u32>()?;
            for (k, &t) in last.iter().enumerate() {
                if !finished[k] {
                    if t == self.cfg.eos_token_id { finished[k] = true } else { out[k].push(t) }
                }
            }
            if finished.iter().all(|f| *f) {
                break;
            }
        }
        out.iter().map(|ids| self.tok.decode(ids, true).map_err(|e| anyhow!("{e}"))).collect()
    }
}

/// A chapter cut into sentences (what the model translates) and how to put them back:
/// for each block, its lines, each a list of sentence indices.
struct Plan {
    sentences: Vec<String>,
    blocks: Vec<Vec<Vec<usize>>>,
}

impl Plan {
    fn new(blocks: &[String]) -> Self {
        let mut sentences = vec![];
        let blocks = blocks
            .iter()
            .map(|b| {
                b.split('\n')
                    .map(|line| {
                        line.split_sentence_bounds()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|s| {
                                sentences.push(s.to_string());
                                sentences.len() - 1
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect();
        Self { sentences, blocks }
    }

    fn assemble(&self, out: &[String]) -> Vec<String> {
        self.blocks
            .iter()
            .map(|lines| lines.iter().map(|ids| ids.iter().map(|&i| out[i].as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n"))
            .collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct TranslateState {
    /// Id returned by the `translate` call this state belongs to. Ignore states from older runs.
    pub job: u64,
    /// Detected language of the original text.
    pub from: Option<&'static str>,
    /// Sentences translated so far, of `total` (for a progress bar).
    pub done: usize,
    pub total: usize,
    /// The whole chapter is translated: `Translator::blocks()` has it.
    pub finished: bool,
    pub error: Option<String>,
}

enum Cmd {
    Translate { id: u64, cache: PathBuf, blocks: Vec<String>, to: String },
    /// Chapters to translate into the cache once nothing is in front of them; replaces the last list.
    Ahead { chapters: Vec<Vec<String>>, to: String },
    /// Stop everything (the reader shows the original again).
    Stop,
    /// Stop and free the model (~300 MB while loaded).
    Unload,
}

/// Background translator. The reader asks for the chapter on screen (`translate`) and for the
/// ones after it (`translate_ahead`); a finished chapter is cached on disk, so it opens instantly,
/// and an interrupted one keeps what it had, so going back to it picks up where it stopped.
pub struct Translator {
    tx: Sender<Cmd>,
    state: Arc<Shared>,
    next_job: std::sync::atomic::AtomicU64,
}

impl Default for Translator {
    fn default() -> Self {
        Self::new()
    }
}

impl Translator {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new((TranslateState::default(), vec![])));
        let st = state.clone();
        std::thread::Builder::new().name("fander-translate".into()).spawn(move || worker(rx, &st)).expect("spawn translate thread");
        Self { tx, state, next_job: 1.into() }
    }

    /// Translates `blocks` (one chapter's block texts) into `to`, ahead of anything else.
    /// A cached chapter is finished before this returns.
    pub fn translate(&self, blocks: Vec<String>, to: &str) -> u64 {
        let cache = cache_path(&blocks, to);
        let id = self.new_job();
        if let Some(done) = read_cache(&cache, blocks.len()) {
            let mut s = self.state.lock().unwrap();
            s.0.from = detect(&blocks.join("\n"));
            (s.0.done, s.0.total, s.0.finished) = (1, 1, true);
            s.1 = done.into_iter().map(Some).collect();
        } else {
            let _ = self.tx.send(Cmd::Translate { id, cache, blocks, to: to.into() });
        }
        id
    }

    /// Translates these chapters into the cache in the background, after the current one.
    pub fn translate_ahead(&self, chapters: Vec<Vec<String>>, to: &str) {
        let _ = self.tx.send(Cmd::Ahead { chapters, to: to.into() });
    }

    fn new_job(&self) -> u64 {
        let id = self.next_job.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        *self.state.lock().unwrap() = (TranslateState { job: id, ..Default::default() }, vec![]);
        id
    }

    pub fn stop(&self) {
        self.new_job();
        let _ = self.tx.send(Cmd::Stop);
    }

    /// Stops and frees the model; the next `translate` loads it again.
    pub fn unload(&self) {
        self.new_job();
        let _ = self.tx.send(Cmd::Unload);
    }

    pub fn state(&self) -> TranslateState {
        self.state.lock().unwrap().0.clone()
    }

    /// The current job's translated blocks once it has finished (empty before).
    pub fn blocks(&self) -> Vec<Option<String>> {
        self.state.lock().unwrap().1.clone()
    }
}

/// Where a finished chapter's translation is kept, keyed by its text.
/// shortcut: cached chapters are never pruned (a few KB each); clear them with the book if it grows.
fn cache_path(blocks: &[String], to: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    blocks.hash(&mut h);
    paths::data_dir().join("translations").join(format!("{:016x}-{to}.json", h.finish()))
}

fn read_cache(cache: &PathBuf, len: usize) -> Option<Vec<String>> {
    std::fs::read(cache).ok().and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok()).filter(|d| d.len() == len)
}

type Shared = Mutex<(TranslateState, Vec<Option<String>>)>;

struct Work {
    /// Foreground job id (None: translating ahead, into the cache only).
    id: Option<u64>,
    cache: PathBuf,
    blocks: Vec<String>,
    to: String,
}

fn worker(rx: Receiver<Cmd>, state: &Shared) {
    let mut engine: Option<Engine> = None;
    let mut front: Option<Work> = None;
    let mut ahead: std::collections::VecDeque<Work> = Default::default();
    // Sentences already translated in chapters that were interrupted, by cache path.
    let mut partial: std::collections::HashMap<PathBuf, Vec<Option<String>>> = Default::default();
    loop {
        // Take every waiting command; block only when there is nothing to do.
        let mut cmd = if front.is_none() && ahead.is_empty() { rx.recv().ok() } else { rx.try_recv().ok() };
        if front.is_none() && ahead.is_empty() && cmd.is_none() {
            return; // the Translator was dropped
        }
        while let Some(c) = cmd.take() {
            match c {
                Cmd::Translate { id, cache, blocks, to } => front = Some(Work { id: Some(id), cache, blocks, to }),
                Cmd::Ahead { chapters, to } => {
                    ahead = chapters.into_iter().map(|blocks| Work { id: None, cache: cache_path(&blocks, &to), blocks, to: to.clone() }).collect();
                }
                Cmd::Stop => (front, ahead) = (None, Default::default()),
                Cmd::Unload => (front, ahead, engine) = (None, Default::default(), None),
            }
            cmd = rx.try_recv().ok();
        }
        let Some(work) = front.take().or_else(|| ahead.pop_front()) else { continue };
        if work.id.is_none() && work.cache.exists() {
            continue;
        }
        let job = state.lock().unwrap().0.job;
        let update = |f: &mut dyn FnMut(&mut TranslateState, &mut Vec<Option<String>>)| {
            let mut s = state.lock().unwrap();
            let (st, b) = &mut *s;
            if Some(st.job) == work.id {
                f(st, b);
            }
        };
        // A foreground job stops when another replaces it; translating ahead stops for any new job.
        let stop = || state.lock().unwrap().0.job != work.id.unwrap_or(job);
        let from = detect(&work.blocks.join("\n"));
        update(&mut |s, _| s.from = from);
        match run(&mut engine, &work, from, &mut partial, &update, &stop) {
            Ok(Some(done)) => {
                let _ = std::fs::create_dir_all(work.cache.parent().unwrap());
                let _ = std::fs::write(&work.cache, serde_json::to_vec(&done).unwrap_or_default());
                update(&mut |s, b| {
                    *b = done.iter().cloned().map(Some).collect();
                    s.finished = true;
                });
            }
            Ok(None) if work.id.is_none() => ahead.push_front(work), // resumed after the job in front
            Ok(None) => {}
            Err(e) => update(&mut |s, _| s.error = Some(format!("{e:#}"))),
        }
    }
}

/// Translates one chapter, resuming from `partial` and leaving what it did there if stopped.
/// Returns the translated blocks, or None if stopped.
fn run(
    engine: &mut Option<Engine>,
    work: &Work,
    from: Option<&str>,
    partial: &mut std::collections::HashMap<PathBuf, Vec<Option<String>>>,
    update: &(dyn Fn(&mut dyn FnMut(&mut TranslateState, &mut Vec<Option<String>>)) + Sync),
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<Option<Vec<String>>> {
    let to = work.to.as_str();
    if from == Some(to) {
        return Ok(Some(work.blocks.clone()));
    }
    let from = from.ok_or_else(|| anyhow!("couldn't tell which language this chapter is in"))?;
    if !can_translate(from, to) {
        let name = |c: &str| lang(c).map_or(c.to_string(), |l| l.name.to_string());
        bail!("{} stories can't be translated into {} yet", name(from), name(to));
    }
    if engine.as_ref().is_none_or(|e| e.to != to) {
        *engine = None; // free the old model before loading another
        *engine = Some(Engine::load(to)?);
    }
    let plan = Plan::new(&work.blocks);
    let out = Mutex::new(partial.remove(&work.cache).filter(|p| p.len() == plan.sentences.len()).unwrap_or_else(|| vec![None; plan.sentences.len()]));
    let skip: Vec<bool> = out.lock().unwrap().iter().map(Option::is_some).collect();
    let total = plan.sentences.len();
    let count = std::sync::atomic::AtomicUsize::new(skip.iter().filter(|s| **s).count());
    update(&mut |s, _| (s.done, s.total) = (count.load(std::sync::atomic::Ordering::Relaxed), total));
    let finished = engine.as_ref().unwrap().translate_all(&plan.sentences, &skip, workers(), stop, &|i, text| {
        out.lock().unwrap()[i] = Some(text);
        let n = count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        update(&mut |s, _| s.done = n);
    });
    let out = out.into_inner().unwrap();
    if !finished? {
        partial.insert(work.cache.clone(), out);
        return Ok(None);
    }
    Ok(Some(plan.assemble(&out.into_iter().map(Option::unwrap_or_default).collect::<Vec<_>>())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_languages() {
        assert_eq!(detect("He opened the door and saw that she was still there, waiting for him."), Some("en"));
        assert_eq!(detect("Él abrió la puerta y vio que ella todavía estaba allí, esperándolo con los ojos cerrados."), Some("es"));
        assert_eq!(detect("Ele abriu a porta e viu que ela ainda estava lá, esperando por ele. Não disse nada."), Some("pt"));
        assert_eq!(detect("Il ouvrit la porte et vit qu'elle était encore là, qui l'attendait dans le noir."), Some("fr"));
        assert_eq!(detect("こんにちは"), None);
    }

    #[test]
    fn voices_follow_the_language() {
        assert_eq!(voice_for("es", 3), 28, "an English voice can't read Spanish");
        assert_eq!(voice_for("es", 29), 29, "a Spanish voice is kept");
        assert_eq!(voice_for("en", 21), 21, "British English counts as English");
    }

    #[test]
    fn plan_round_trips() {
        let blocks = ["One. Two!\nThree".to_string(), String::new(), "Four.".into()];
        let p = Plan::new(&blocks);
        assert_eq!(p.sentences, ["One.", "Two!", "Three", "Four."]);
        assert_eq!(p.assemble(&p.sentences), blocks, "sentences go back where they came from");
    }

    #[test]
    fn pairs() {
        assert!(can_translate("en", "es") && can_translate("pt", "en") && can_translate("en", "pt"));
        assert!(!can_translate("es", "pt") && !can_translate("en", "en") && !can_translate("en", "de"));
    }

    /// Downloads ~300 MB on first run; run with `cargo test -p fander-core -- --ignored translates`.
    #[test]
    #[ignore]
    fn translates_english_to_spanish() {
        if !model_installed("es") {
            install_model("es", |_, _| {}).unwrap();
        }
        let e = Engine::load("es").unwrap();
        let t = std::time::Instant::now();
        let out = e.translate("The cat is sleeping on the table. It was a long day.\nHarry smiled.").unwrap();
        assert!(out.contains('.') && out.split('.').count() >= 4, "every sentence is kept: {out}");
        eprintln!("{out:?} in {:?}", t.elapsed());
        assert!(out.to_lowercase().contains("gato"), "{out}");
        assert_eq!(out.lines().count(), 2, "line breaks are kept");
    }

    /// The background worker: blocks arrive in order, a second run of the same chapter comes from the cache.
    #[test]
    #[ignore]
    fn translator_streams_and_caches() {
        let t = Translator::new();
        let blocks = vec!["The cat is sleeping.".to_string(), String::new(), "Harry smiled at her.".into()];
        let _ = std::fs::remove_file(cache_path(&blocks, "es"));
        let wait = |job| loop {
            let s = t.state();
            if s.job == job && (s.finished || s.error.is_some()) {
                return s;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let s = wait(t.translate(blocks.clone(), "es"));
        assert_eq!((s.error, s.done, s.from), (None, 2, Some("en")), "two sentences");
        let out = t.blocks();
        assert!(out[0].as_deref().unwrap().contains("gato") && out[1].as_deref() == Some(""), "{out:?}");
        let started = std::time::Instant::now();
        wait(t.translate(blocks.clone(), "es"));
        assert!(started.elapsed().as_millis() < 100, "cached");
        std::fs::remove_file(cache_path(&blocks, "es")).unwrap();
    }

    /// Speed by worker count; run with RAYON_NUM_THREADS=1 and `--nocapture`.
    #[test]
    #[ignore]
    fn bench_workers() {
        let para = "Izuku saw that the fight had been pushed out of the alleyway into the street. Shoto clearly thought having more room to use his quirk was more beneficial to him. He didn't see Native anywhere, maybe the fear of hitting him was a reason. What was more surprising was the presence of a certain engine-limbed student. Tenya was in the middle of clashing with Stain, flipping multiple times to kick as often as possible. His steel armor was batting away Stain's weapons as quickly as he could raise them.";
        // A real chapter when one is in the library (varied sentence lengths), else the paragraph.
        let books = paths::books_dir();
        let chapter = std::fs::read_dir(&books).ok().and_then(|mut d| d.find_map(|e| crate::book::open(&e.ok()?.path()).ok())).map(|d| d.chapters.into_iter().find(|c| c.blocks.len() > 40).unwrap().blocks.into_iter().map(|b| b.text).collect::<Vec<_>>());
        let plan = Plan::new(&chapter.unwrap_or_else(|| vec![para.to_string(); 6]));
        let e = Engine::load("es").unwrap();
        let skip = vec![false; plan.sentences.len()];
        let counts: Vec<usize> = std::env::var("BENCH_WORKERS").map_or(vec![1, 2, 4, 6, 8], |v| v.split(',').filter_map(|n| n.parse().ok()).collect());
        for w in counts {
            let t = std::time::Instant::now();
            e.translate_all(&plan.sentences, &skip, w, &|| false, &|_, _| {}).unwrap();
            eprintln!("{w} workers: {} sentences in {:?}", plan.sentences.len(), t.elapsed());
        }
    }

    /// Each language's model loads and translates (downloads ~1.2 GB on first run).
    #[test]
    #[ignore]
    fn every_language_translates() {
        for (to, text, want) in [
            ("es", "The cat is sleeping.", "gato"),
            ("pt", "The cat is sleeping. You are my friend.", "você"),
            ("fr", "The cat is sleeping.", "chat"),
            ("en", "El gato está durmiendo.", "cat"),
            ("en", "O gato está dormindo.", "cat"),
            ("en", "Le chat dort.", "cat"),
        ] {
            if !model_installed(to) {
                install_model(to, |_, _| {}).unwrap();
            }
            let out = Engine::load(to).unwrap().translate(text).unwrap();
            eprintln!("{to}: {out}");
            assert!(out.to_lowercase().contains(want), "{to}: {out}");
        }
    }
}
