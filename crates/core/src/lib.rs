//! Fander core: everything that is not UI. Shared by the GPUI desktop app and,
//! later, the Flutter app (via flutter_rust_bridge). No UI types in here.

pub mod book;
pub mod covers;
pub mod library;
mod marian;
pub mod paths;
pub mod source;
pub mod stats;
pub mod sync;
pub mod translate;
pub mod tts;
pub mod update;

/// "12.3k", "1.2M".
pub fn compact(n: i64) -> String {
    match n {
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 10_000 => format!("{}k", n / 1000),
        n if n >= 1_000 => format!("{:.1}k", n as f64 / 1e3),
        n => n.to_string(),
    }
}
