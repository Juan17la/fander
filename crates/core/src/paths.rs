use std::path::PathBuf;
use std::sync::OnceLock;

static OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

/// Sets the data root for platforms where `dirs` has no answer (Android gives `None`).
/// Call once at startup, before anything else touches the library; later calls are ignored.
pub fn set_data_dir(dir: PathBuf) {
    let _ = OVERRIDE.set(dir);
}

/// Root for all app data. `set_data_dir`, then `FANDER_DATA_DIR`, override it (tests, portable installs).
pub fn data_dir() -> PathBuf {
    let dir = OVERRIDE
        .get()
        .cloned()
        .or_else(|| std::env::var_os("FANDER_DATA_DIR").map(PathBuf::from))
        .unwrap_or_else(|| dirs::data_dir().unwrap_or_else(|| ".".into()).join("fander"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn books_dir() -> PathBuf {
    sub("books")
}

pub fn models_dir() -> PathBuf {
    sub("models")
}

fn sub(name: &str) -> PathBuf {
    let dir = data_dir().join(name);
    let _ = std::fs::create_dir_all(&dir);
    dir
}
