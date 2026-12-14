//! Generated-cover art: a fandom's own hue and drawings, read from the repo's `covers/` folder
//! (embedded at build time by build.rs). Shared by the desktop and mobile apps; how to add a
//! fandom is in covers/README.md.

use serde::Deserialize;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/covers.rs"));

/// One drawing for a cover: an SVG (viewBox 0 0 170 221, the cover above its author band) drawn
/// in one ink color, plus the cover's hue (degrees) and how light it is (0..1).
#[derive(Debug, Clone, PartialEq)]
pub struct Art {
    /// Path under covers/, e.g. "naruto/kunai.svg" (desktop serves it as an asset).
    pub path: &'static str,
    pub svg: &'static str,
    pub hue: f32,
    pub shade: f32,
}

/// `covers/<folder>/fandom.json`.
#[derive(Deserialize)]
struct Manifest {
    #[allow(dead_code)] // for people reading the file
    name: String,
    /// Lower-case pieces of AO3's fandom tag; any one matching picks this fandom.
    #[serde(rename = "match")]
    keys: Vec<String>,
    hue: f32,
}

struct Fandom {
    folder: &'static str,
    keys: Vec<String>,
    hue: f32,
    art: Vec<(&'static str, &'static str)>,
}

/// Folders starting with `_` hold the patterns for fandoms without their own art.
const DEFAULT: &str = "_default";

fn fandoms() -> &'static [Fandom] {
    static T: OnceLock<Vec<Fandom>> = OnceLock::new();
    T.get_or_init(|| {
        let mut out: Vec<Fandom> = vec![];
        for &(path, text) in FILES {
            let (folder, file) = path.split_once('/').unwrap_or(("", path));
            if out.last().is_none_or(|f| f.folder != folder) {
                out.push(Fandom { folder, keys: vec![], hue: 0., art: vec![] });
            }
            let f = out.last_mut().unwrap();
            if file == "fandom.json" {
                match serde_json::from_str::<Manifest>(text) {
                    Ok(m) => (f.keys, f.hue) = (m.keys.iter().map(|k| k.to_lowercase()).collect(), m.hue),
                    Err(e) => eprintln!("covers/{path}: {e}"),
                }
            } else if file.ends_with(".svg") {
                f.art.push((path, text));
            }
        }
        out.retain(|f| !f.art.is_empty());
        out
    })
}

/// The art for a story: its fandom's when covers/ has one, else a default pattern in a hue taken
/// from the fandom's name. Which drawing (of several) and the exact shade follow the title, so a
/// shelf of one fandom still varies but a story always looks the same.
pub fn cover_art(fandom: &str, title: &str) -> Art {
    let f = fandom.to_lowercase();
    let t = seed_hash(title);
    let all = fandoms();
    let own = all.iter().find(|x| !x.folder.starts_with('_') && x.keys.iter().any(|k| f.contains(k.as_str())));
    let (pool, hue) = match own {
        Some(x) => (x, x.hue),
        None => match all.iter().find(|x| x.folder == DEFAULT) {
            Some(d) => (d, ((seed_hash(&f) >> 4) % 360) as f32),
            None => return Art { path: "", svg: "", hue: (seed_hash(&f) % 360) as f32, shade: 0.5 },
        },
    };
    let (path, svg) = pool.art[(t % pool.art.len() as u32) as usize];
    Art { path, svg, hue: (hue + (t >> 12) as f32 % 16. - 8.).rem_euclid(360.), shade: (t >> 5) as f32 % 8. / 7. }
}

/// An embedded file under covers/ by path (for the desktop asset loader).
pub fn file(path: &str) -> Option<&'static str> {
    FILES.binary_search_by(|(p, _)| (*p).cmp(path)).ok().map(|i| FILES[i].1)
}

/// FNV-1a: stable per string on every platform.
pub fn seed_hash(seed: &str) -> u32 {
    seed.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks every contribution: manifests parse, drawings are SVGs with the cover's viewBox.
    #[test]
    fn every_cover_file_is_valid() {
        for &(path, text) in FILES {
            if path.ends_with("fandom.json") {
                let m: Manifest = serde_json::from_str(text).unwrap_or_else(|e| panic!("covers/{path}: {e}"));
                assert!(!m.keys.is_empty() && (0. ..360.).contains(&m.hue), "covers/{path}: needs match words and a hue 0-359");
            } else {
                let doc = roxmltree::Document::parse(text).unwrap_or_else(|e| panic!("covers/{path}: {e}"));
                assert_eq!(doc.root_element().attribute("viewBox"), Some("0 0 170 221"), "covers/{path}: viewBox must be \"0 0 170 221\"");
            }
        }
        for f in fandoms() {
            assert!(f.folder.starts_with('_') || !f.keys.is_empty(), "covers/{}/ has drawings but no fandom.json", f.folder);
        }
    }

    #[test]
    fn fandoms_pick_their_art() {
        assert!(cover_art("Naruto", "A").path.starts_with("naruto/"));
        assert!(cover_art("Boku no Hero Academia | My Hero Academia", "A").path.starts_with("my-hero-academia/"));
        assert!(cover_art("High School DxD", "A").path.starts_with("high-school-dxd/"));
        assert!(cover_art("Some Small Fandom", "A").path.starts_with("_default/"));
        assert_eq!(cover_art("Naruto", "Same"), cover_art("Naruto", "Same"));
        let naruto: std::collections::HashSet<_> = (0..200).map(|i| cover_art("Naruto", &i.to_string()).path).collect();
        assert!(naruto.len() >= 6, "Naruto stories spread over its variants");
        assert_eq!(file("naruto/fandom.json").is_some(), true);
    }
}
