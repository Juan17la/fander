//! Embeds every file under the repo's `covers/` folder (fandom cover art), so adding a cover is
//! dropping files there: no code to touch. See covers/README.md.

use std::{env, fs, path::Path};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../covers");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = vec![];
    for dir in fs::read_dir(&root).expect("covers/ folder") {
        let dir = dir.unwrap().path();
        if !dir.is_dir() {
            continue;
        }
        println!("cargo:rerun-if-changed={}", dir.display());
        for f in fs::read_dir(&dir).unwrap() {
            let f = f.unwrap().path();
            if matches!(f.extension().and_then(|e| e.to_str()), Some("svg" | "json")) {
                let rel = format!("{}/{}", dir.file_name().unwrap().to_str().unwrap(), f.file_name().unwrap().to_str().unwrap());
                files.push((rel, fs::canonicalize(&f).unwrap()));
            }
        }
    }
    files.sort();
    let body: String = files.iter().map(|(rel, abs)| format!("    ({rel:?}, include_str!({:?})),\n", abs.display().to_string())).collect();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("covers.rs");
    fs::write(out, format!("/// (path under covers/, contents), sorted by path.\nstatic FILES: &[(&str, &str)] = &[\n{body}];\n")).unwrap();
}
