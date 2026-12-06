//! Dev check: `cargo run --release --example smoke -- <story-url|file>`
//! Downloads/imports into the library, times parsing, and times TTS on the first sentences.
use fander_core::{book, library, tts};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let arg = std::env::args().nth(1).expect("pass a story URL or file");
    let lib = library::Library::open_default()?;
    let t = Instant::now();
    let inc = if arg.starts_with("http") {
        library::Incoming::from_url(&arg, lib.setting("ao3_cookie").as_deref())?
    } else {
        library::Incoming::from_file(arg.as_ref())?
    };
    let id = lib.add(inc)?;
    println!("added book {id} in {:?}", t.elapsed());
    let entry = lib.list()?.into_iter().find(|e| e.id == id).unwrap();

    let t = Instant::now();
    let doc = book::open(&entry.path)?;
    println!("parsed '{}' by {}: {} chapters, {} words in {:?}", doc.title, doc.author, doc.chapters.len(), doc.word_count(), t.elapsed());

    if !tts::model_installed() {
        println!("installing voice model...");
        tts::install_model(|_, _| {})?;
    }
    let ch = doc.chapters.iter().find(|c| c.blocks.len() > 5).unwrap_or(&doc.chapters[0]);
    let block = ch.blocks.iter().find(|b| b.sentences().len() > 1).unwrap_or(&ch.blocks[0]);
    let sentence = &block.text[block.sentences()[0].clone()];
    let t = Instant::now();
    tts::synthesize("Hi.", tts::DEFAULT_VOICE, 1.0)?;
    let load = t.elapsed();
    println!("model load + tiny utterance: {load:?}");
    let t = Instant::now();
    let (samples, rate) = tts::synthesize(sentence, tts::DEFAULT_VOICE, 1.0)?;
    let secs = samples.len() as f32 / rate as f32;
    println!("tts: {secs:.1}s of audio in {:?} (incl. model load) for: {sentence}", t.elapsed());
    Ok(())
}
