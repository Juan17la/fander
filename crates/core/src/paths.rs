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

/// Stories go to Documents/Fander so people can find them; the database and voices stay in the data root.
/// Overridden roots (Android, tests, portable) keep books inside the root.
pub fn books_dir() -> PathBuf {
    if OVERRIDE.get().is_some() || std::env::var_os("FANDER_DATA_DIR").is_some() {
        return sub("books");
    }
    let Some(dir) = dirs::document_dir().map(|d| d.join("Fander")) else { return sub("books") };
    let old = data_dir().join("books");
    // Older versions kept books in the data root: move them once. If the move fails
    // (e.g. Documents on another drive), keep using the old folder rather than lose the library.
    if !dir.exists() && old.exists() && std::fs::rename(&old, &dir).is_err() {
        return old;
    }
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn models_dir() -> PathBuf {
    sub("models")
}

fn sub(name: &str) -> PathBuf {
    let dir = data_dir().join(name);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
mod tests {
    /// Moves an old library into Documents/Fander. Changes HOME/XDG vars, so run it alone:
    /// `cargo test -p fander-core books_move -- --ignored`
    #[test]
    #[ignore]
    #[cfg(target_os = "linux")]
    fn books_move_to_documents() {
        let root = std::env::temp_dir().join(format!("fander-paths-{}", std::process::id()));
        let (home, docs) = (root.join("home"), root.join("home/Docs"));
        std::fs::create_dir_all(home.join(".config")).unwrap();
        std::fs::create_dir_all(home.join("data/fander/books")).unwrap();
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(home.join(".config/user-dirs.dirs"), "XDG_DOCUMENTS_DIR=\"$HOME/Docs\"\n").unwrap();
        std::fs::write(home.join("data/fander/books/a.epub"), "x").unwrap();
        unsafe {
            std::env::remove_var("FANDER_DATA_DIR");
            std::env::set_var("HOME", &home);
            std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
            std::env::set_var("XDG_DATA_HOME", home.join("data"));
        }
        assert_eq!(super::books_dir(), docs.join("Fander"));
        assert!(docs.join("Fander/a.epub").exists());
        assert!(!home.join("data/fander/books").exists());
        assert_eq!(super::books_dir(), docs.join("Fander")); // second call: no-op
        let _ = std::fs::remove_dir_all(root);
    }
}
