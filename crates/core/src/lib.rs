//! Fander core: everything that is not UI. Shared by the GPUI desktop app and,
//! later, the Flutter app (via flutter_rust_bridge). No UI types in here.

pub mod book;
pub mod library;
mod marian;
pub mod paths;
pub mod source;
pub mod stats;
pub mod sync;
pub mod translate;
pub mod tts;
pub mod update;
