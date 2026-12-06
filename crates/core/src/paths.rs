use std::path::PathBuf;

/// Root for all app data. `FANDER_DATA_DIR` overrides it (tests, portable installs).
pub fn data_dir() -> PathBuf {
    let dir = std::env::var_os("FANDER_DATA_DIR")
        .map(PathBuf::from)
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
