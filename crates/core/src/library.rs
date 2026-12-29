//! The local library: book files on disk + a SQLite index (progress, metadata, settings).

use crate::{book, paths, source};
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};

/// Relationship tags and the rest. Sites list relationships first and write them "A/B" or
/// "A & B", so they are the leading run of tags shaped like that, up to a trope with a slash.
/// shortcut: guessed from the tag text since sites don't label them; store the kind if this misfires.
/// `splitTags` in apps/mobile/lib/widgets.dart does the same: change both.
pub fn split_tags(tags: &[String]) -> (&[String], &[String]) {
    const TROPES: [&str; 6] = ["hurt/comfort", "action/adventure", "alpha/beta/omega", "dom/sub", "implied/referenced", "rape/non-con"];
    let ship = |t: &&String| (t.contains('/') || t.contains(" & ")) && !TROPES.iter().any(|x| t.to_lowercase().contains(x));
    tags.split_at(tags.iter().take_while(ship).count())
}

/// Descriptive metadata shown on covers, cards and previews.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub title: String,
    pub author: String,
    pub site: String,
    pub fandoms: Vec<String>,
    pub tags: Vec<String>,
    pub summary: String,
    pub rating: String,
    /// "Complete", "In progress" or empty.
    pub status: String,
    pub chapters: i64,
    pub words: i64,
    /// Kudos/votes and hits/reads when it was downloaded (0 if unknown), for covers.
    pub likes: i64,
    pub reads: i64,
    /// Cover image link from the site (Wattpad); empty means a generated cover.
    pub cover: String,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: i64,
    pub meta: Meta,
    pub source_url: Option<String>,
    pub path: PathBuf,
    /// Reading position.
    pub chapter: i64,
    pub block: i64,
    /// 0.0..=1.0 of the whole book.
    pub progress: f64,
}

/// A book fetched/read but not yet stored. Built off the UI thread (slow: network + parse),
/// then handed to `Library::add` (fast).
pub struct Incoming {
    bytes: Vec<u8>,
    ext: String,
    source_url: Option<String>,
    meta: Meta,
    /// When a download began (unix seconds): a story deleted after that isn't added back.
    started: Option<i64>,
    /// A file the user picked: it goes to the top even when it is already in the library.
    imported: bool,
}

impl Incoming {
    /// Looks the story up and downloads it (used by "Update").
    pub fn from_url(url: &str, ao3_cookie: Option<&str>) -> Result<Self> {
        let info = source::fetch_info(url, ao3_cookie)?;
        Self::from_info(&info, ao3_cookie)
    }

    /// Downloads a story previously looked up with `source::fetch_info`.
    pub fn from_info(info: &source::StoryInfo, ao3_cookie: Option<&str>) -> Result<Self> {
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).ok();
        let bytes = source::download(info, ao3_cookie)?;
        let ext = info.format();
        let doc = match ext {
            "html" => book::parse_html_document(&String::from_utf8_lossy(&bytes), &info.title),
            _ => book::parse_epub(&bytes)?,
        };
        let mut inc = Self::new(bytes, ext, Some(info.url.clone()), &doc);
        inc.started = started;
        // Site metadata is richer than what ends up inside the EPUB.
        let m = &mut inc.meta;
        let pick = |a: &str, b: &mut String| {
            if !a.is_empty() {
                *b = a.to_string()
            }
        };
        pick(&info.title, &mut m.title);
        pick(&info.author, &mut m.author);
        pick(&info.summary, &mut m.summary);
        m.site = info.site.clone();
        m.rating = info.rating.clone();
        m.status = info.status.clone();
        m.likes = info.likes as i64;
        m.reads = info.reads as i64;
        m.cover = info.cover.clone();
        if !info.fandoms.is_empty() {
            m.fandoms = info.fandoms.clone();
        }
        if !info.tags.is_empty() {
            m.tags = info.tags.clone();
        }
        Ok(inc)
    }

    pub fn from_file(path: &Path) -> Result<Self> {
        let doc = book::open(path)?;
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("txt").to_ascii_lowercase();
        let mut inc = Self::new(std::fs::read(path)?, &ext, None, &doc);
        inc.meta.site = "Imported".into();
        inc.imported = true;
        Ok(inc)
    }

    /// A book received from another device by sync: its file and the metadata that came with it.
    pub fn from_parts(bytes: Vec<u8>, ext: &str, source_url: Option<String>, meta: Meta) -> Self {
        Self { bytes, ext: ext.into(), source_url, meta, started: None, imported: false }
    }

    fn sync_key(&self) -> String {
        sync_key(self.source_url.as_deref(), &self.bytes)
    }

    fn new(bytes: Vec<u8>, ext: &str, source_url: Option<String>, doc: &book::Document) -> Self {
        let meta = Meta {
            title: if doc.title.is_empty() { "Untitled".into() } else { doc.title.clone() },
            author: doc.author.clone(),
            tags: doc.tags.clone(),
            summary: doc.summary.clone(),
            chapters: doc.chapters.len() as i64,
            words: doc.word_count() as i64,
            ..Default::default()
        };
        Self { bytes, ext: ext.into(), source_url, meta, started: None, imported: false }
    }
}

/// A named set of books: made by the user, or a downloaded list (`source_url` is the list's link).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub source_url: Option<String>,
    /// In the order they were added.
    pub books: Vec<i64>,
}

pub struct Library {
    pub(crate) db: Connection,
    books_dir: PathBuf,
}

const LIST_SEP: &str = "\u{1f}";

fn join(v: &[String]) -> String {
    v.join(LIST_SEP)
}

fn split(s: String) -> Vec<String> {
    s.split(LIST_SEP).filter(|t| !t.is_empty()).map(str::to_string).collect()
}

impl Library {
    pub fn open_default() -> Result<Self> {
        Self::open(&paths::data_dir().join("library.db"), paths::books_dir())
    }

    pub fn open(db_path: &Path, books_dir: PathBuf) -> Result<Self> {
        let db = Connection::open(db_path).context("opening library database")?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS books(
                id INTEGER PRIMARY KEY,
                title TEXT NOT NULL,
                author TEXT NOT NULL DEFAULT '',
                source_url TEXT UNIQUE,
                file TEXT NOT NULL,
                chapters INTEGER NOT NULL DEFAULT 0,
                words INTEGER NOT NULL DEFAULT 0,
                chapter INTEGER NOT NULL DEFAULT 0,
                block INTEGER NOT NULL DEFAULT 0,
                added INTEGER NOT NULL DEFAULT (unixepoch()),
                opened INTEGER);
             CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             -- Deleted books, so sync deletes them on the other device instead of copying them back.
             CREATE TABLE IF NOT EXISTS removed(key TEXT PRIMARY KEY, at INTEGER NOT NULL);
             -- Groups the user makes or that downloaded lists become; a book can be in several.
             CREATE TABLE IF NOT EXISTS groups(id INTEGER PRIMARY KEY, name TEXT NOT NULL, source_url TEXT UNIQUE, added INTEGER NOT NULL DEFAULT (unixepoch()));
             CREATE TABLE IF NOT EXISTS group_books(group_id INTEGER NOT NULL, book_id INTEGER NOT NULL, PRIMARY KEY(group_id, book_id));",
        )?;
        // Columns added after the first release; ALTER fails harmlessly when they exist.
        for col in [
            "site TEXT NOT NULL DEFAULT ''",
            "fandoms TEXT NOT NULL DEFAULT ''",
            "tags TEXT NOT NULL DEFAULT ''",
            "summary TEXT NOT NULL DEFAULT ''",
            "rating TEXT NOT NULL DEFAULT ''",
            "status TEXT NOT NULL DEFAULT ''",
            "progress REAL NOT NULL DEFAULT 0",
            // When the book file last changed (download/update/sync), for sync to pick the newer copy.
            "updated INTEGER NOT NULL DEFAULT 0",
            "likes INTEGER NOT NULL DEFAULT 0",
            "reads INTEGER NOT NULL DEFAULT 0",
            "cover TEXT NOT NULL DEFAULT ''",
        ] {
            let _ = db.execute(&format!("ALTER TABLE books ADD COLUMN {col}"), []);
        }
        // Books received by sync before 0.7 were placed by when they arrived: use their file time,
        // as set_synced now does. Only those have a file older than their arrival.
        db.execute("UPDATE books SET added=updated WHERE updated > 0 AND updated < added", [])?;
        db.execute_batch(crate::stats::SCHEMA)?;
        std::fs::create_dir_all(&books_dir)?;
        Ok(Self { db, books_dir })
    }

    /// Stores the book. Re-downloading a URL already in the library replaces the file
    /// (that's how "update" works) and keeps the reading position.
    pub fn add(&self, inc: Incoming) -> Result<i64> {
        let existing = match &inc.source_url {
            Some(url) => self.find_by_url(url)?,
            None => self.find_same_file(&inc)?, // importing a file again keeps the one story
        };
        // Deleted while it was downloading (an update in flight): don't bring it back.
        if existing.is_none()
            && let Some(started) = inc.started
            && self.db.query_row("SELECT at FROM removed WHERE key=?1", [inc.sync_key()], |r| r.get::<_, i64>(0)).optional()?.is_some_and(|at| at >= started)
        {
            bail!("it was deleted while downloading, so it wasn't added back");
        }
        let old: Option<(String, i64, f64)> = match existing {
            Some(id) => self.db.query_row("SELECT file, chapters, progress FROM books WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?,
            None => None,
        };
        let old_file = old.as_ref().map(|o| o.0.clone());
        let file = match &old_file {
            Some(f) if f.ends_with(&format!(".{}", inc.ext)) => f.clone(),
            _ => format!("{}.{}", unique_stem(&inc.meta.title), inc.ext),
        };
        // Write to a temp file then rename, so a crash never leaves a half-written book.
        let tmp = self.books_dir.join(format!("{file}.part"));
        std::fs::write(&tmp, &inc.bytes)?;
        std::fs::rename(&tmp, self.books_dir.join(&file))?;
        // Updated in another format (e.g. AO3 EPUB -> HTML): drop the old file.
        if let Some(old) = old_file.filter(|f| *f != file) {
            let _ = std::fs::remove_file(self.books_dir.join(old));
        }

        let id = match existing {
            Some(id) => id,
            None => {
                self.db.execute("INSERT INTO books(title, file, source_url) VALUES ('', ?1, ?2)", params![file, inc.source_url])?;
                self.db.last_insert_rowid()
            }
        };
        let m = &inc.meta;
        self.db.execute(
            "UPDATE books SET title=?1, author=?2, file=?3, chapters=?4, words=?5, site=?6, fandoms=?7,
             tags=?8, summary=?9, rating=?10, status=?11, likes=?13, reads=?14, cover=?15, updated=unixepoch() WHERE id=?12",
            params![
                m.title, m.author, file, m.chapters, m.words, m.site, join(&m.fandoms), join(&m.tags),
                m.summary, m.rating, m.status, id, m.likes, m.reads, m.cover
            ],
        )?;
        // New chapters: the part read shrinks, so a finished story shows unread chapters again.
        if let Some((_, before, progress)) = old
            && before > 0
            && m.chapters > before
        {
            self.db.execute("UPDATE books SET progress=?1 WHERE id=?2", params![progress * before as f64 / m.chapters as f64, id])?;
        }
        // Importing again brings it to the top; updates and sync leave its place.
        if inc.imported {
            self.db.execute("UPDATE books SET added=unixepoch() WHERE id=?1", [id])?;
        }
        // Added again after being deleted: sync must not delete it on the other device.
        self.db.execute("DELETE FROM removed WHERE key=?1", [inc.sync_key()])?;
        Ok(id)
    }

    /// A story imported from a file earlier with the same title and exactly the same bytes.
    fn find_same_file(&self, inc: &Incoming) -> Result<Option<i64>> {
        let mut stmt = self.db.prepare("SELECT id, file FROM books WHERE source_url IS NULL AND title=?1")?;
        let rows: Vec<(i64, String)> = stmt.query_map([&inc.meta.title], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows.into_iter().find(|(_, f)| std::fs::read(self.books_dir.join(f)).is_ok_and(|b| b == inc.bytes)).map(|r| r.0))
    }

    pub fn find_by_url(&self, url: &str) -> Result<Option<i64>> {
        Ok(self.db.query_row("SELECT id FROM books WHERE source_url=?1", [url.trim()], |r| r.get(0)).optional()?)
    }

    /// Newest first, by when it was last opened or added, whichever is later.
    pub fn list(&self) -> Result<Vec<Entry>> {
        let mut stmt = self.db.prepare(
            "SELECT id, title, author, source_url, file, chapters, words, chapter, block,
                    site, fandoms, tags, summary, rating, status, progress, likes, reads, cover
             FROM books ORDER BY MAX(COALESCE(opened, 0), added) DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Entry {
                id: r.get(0)?,
                meta: Meta {
                    title: r.get(1)?,
                    author: r.get(2)?,
                    chapters: r.get(5)?,
                    words: r.get(6)?,
                    site: r.get(9)?,
                    fandoms: split(r.get(10)?),
                    tags: split(r.get(11)?),
                    summary: r.get(12)?,
                    rating: r.get(13)?,
                    status: r.get(14)?,
                    likes: r.get(16)?,
                    reads: r.get(17)?,
                    cover: r.get(18)?,
                },
                source_url: r.get(3)?,
                path: self.books_dir.join(r.get::<_, String>(4)?),
                chapter: r.get(7)?,
                block: r.get(8)?,
                progress: r.get(15)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// `progress` is the fraction of the whole book read (0.0..=1.0).
    pub fn set_progress(&self, id: i64, chapter: usize, block: usize, progress: f64) -> Result<()> {
        self.db.execute(
            "UPDATE books SET chapter=?1, block=?2, progress=?3, opened=unixepoch() WHERE id=?4",
            params![chapter as i64, block as i64, progress.clamp(0.0, 1.0), id],
        )?;
        Ok(())
    }

    pub fn remove(&self, id: i64) -> Result<()> {
        let row: Option<(String, Option<String>)> =
            self.db.query_row("SELECT file, source_url FROM books WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let file = row.as_ref().map(|r| r.0.clone());
        if let Some((f, url)) = &row {
            let key = sync_key(url.as_deref(), &std::fs::read(self.books_dir.join(f)).unwrap_or_default());
            self.db.execute("INSERT OR REPLACE INTO removed(key, at) VALUES (?1, unixepoch())", [key])?;
        }
        self.db.execute("DELETE FROM books WHERE id=?1", [id])?;
        self.db.execute("DELETE FROM group_books WHERE book_id=?1", [id])?;
        if let Some(f) = file {
            let _ = std::fs::remove_file(self.books_dir.join(f));
        }
        Ok(())
    }

    /// Every group, oldest first, with its books.
    pub fn groups(&self) -> Result<Vec<Group>> {
        let mut stmt = self.db.prepare("SELECT id, name, source_url FROM groups ORDER BY added, id")?;
        let mut groups: Vec<Group> = stmt
            .query_map([], |r| Ok(Group { id: r.get(0)?, name: r.get(1)?, source_url: r.get(2)?, books: vec![] }))?
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt = self.db.prepare("SELECT book_id FROM group_books WHERE group_id=?1 ORDER BY rowid")?;
        for g in &mut groups {
            g.books = stmt.query_map([g.id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        }
        Ok(groups)
    }

    /// A new group; for a downloaded list (`source_url`), the group it already has, if any.
    pub fn create_group(&self, name: &str, source_url: Option<&str>) -> Result<i64> {
        if let Some(url) = source_url
            && let Some(id) = self.db.query_row("SELECT id FROM groups WHERE source_url=?1", [url], |r| r.get(0)).optional()?
        {
            return Ok(id);
        }
        let name = name.trim();
        anyhow::ensure!(!name.is_empty(), "Give the group a name.");
        self.db.execute("INSERT INTO groups(name, source_url) VALUES (?1, ?2)", params![name, source_url])?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn rename_group(&self, id: i64, name: &str) -> Result<()> {
        let name = name.trim();
        anyhow::ensure!(!name.is_empty(), "Give the group a name.");
        self.db.execute("UPDATE groups SET name=?1 WHERE id=?2", params![name, id])?;
        Ok(())
    }

    /// Deletes the group; its books stay in the library.
    pub fn delete_group(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM group_books WHERE group_id=?1", [id])?;
        self.db.execute("DELETE FROM groups WHERE id=?1", [id])?;
        Ok(())
    }

    /// Puts a book in a group (once, however often it is asked).
    pub fn add_to_group(&self, group: i64, book: i64) -> Result<()> {
        self.db.execute("INSERT OR IGNORE INTO group_books(group_id, book_id) VALUES (?1, ?2)", params![group, book])?;
        Ok(())
    }

    pub fn remove_from_group(&self, group: i64, book: i64) -> Result<()> {
        self.db.execute("DELETE FROM group_books WHERE group_id=?1 AND book_id=?2", params![group, book])?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        self.db.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO settings(key, value) VALUES (?1, ?2)", params![key, value])?;
        Ok(())
    }

    pub fn books_dir(&self) -> &Path {
        &self.books_dir
    }

    /// Sync bookkeeping per book: (id, last opened, file last changed), 0 when never.
    pub fn sync_times(&self) -> Result<Vec<(i64, i64, i64)>> {
        let mut stmt = self.db.prepare("SELECT id, COALESCE(opened, 0), updated FROM books")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Deleted books: (sync key, when).
    pub fn removed(&self) -> Result<Vec<(String, i64)>> {
        let mut stmt = self.db.prepare("SELECT key, at FROM removed")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Sets what sync copied from the other device, keeping its timestamps so the next sync
    /// sees both sides as equal (instead of this copy looking newer). A received file takes its
    /// place by the other device's file time, or by its reading time, never by when it arrived.
    pub fn set_synced(&self, id: i64, updated: Option<i64>, position: Option<(i64, i64, f64, i64)>) -> Result<()> {
        if let Some(u) = updated {
            self.db.execute("UPDATE books SET updated=?1, added=MIN(added, ?1) WHERE id=?2", params![u, id])?;
        }
        if let Some((chapter, block, progress, opened)) = position {
            self.db.execute(
                // A book just received by sync takes its place by when it was read, not when it arrived.
                "UPDATE books SET chapter=?1, block=?2, progress=?3, opened=?4,
                 added=CASE WHEN ?6 THEN MIN(added, ?4) ELSE added END WHERE id=?5",
                params![chapter, block, progress, opened, id, updated.is_some()],
            )?;
        }
        Ok(())
    }

    /// Records a deletion that came from the other device, with that device's time.
    pub fn set_removed_at(&self, key: &str, at: i64) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO removed(key, at) VALUES (?1, ?2)", params![key, at])?;
        Ok(())
    }
}

/// Names the same book on every device: its story URL, or for imported files a hash of the file.
pub fn sync_key(source_url: Option<&str>, bytes: &[u8]) -> String {
    match source_url {
        Some(url) => url.trim().to_string(),
        // FNV-1a: stable across devices and Rust versions (std's hasher is not).
        None => format!("file:{:016x}", bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))),
    }
}

/// Filesystem-safe, collision-free file stem from a title.
fn unique_stem(title: &str) -> String {
    let slug: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .take(60)
        .collect();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{slug}-{:x}", nanos as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relationships_are_the_leading_run() {
        let split = |tags: &[&str]| {
            let tags: Vec<String> = tags.iter().map(|t| t.to_string()).collect();
            split_tags(&tags).0.len()
        };
        assert_eq!(split(&["A/B", "C & D", "Naruto", "Alpha/Beta/Omega Dynamics"]), 2);
        // No characters in between: the trope still isn't a ship, nor when it is the first tag.
        assert_eq!(split(&["A/B", "Emotional Hurt/Comfort", "Fluff"]), 1);
        assert_eq!(split(&["Hurt/Comfort", "Fluff"]), 0);
    }

    #[test]
    fn updates_keep_new_chapters_unread_and_dont_revive_deleted_stories() {
        let dir = std::env::temp_dir().join(format!("fander-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("books")).unwrap();
        let lib = Library::open(&dir.join("t.db"), dir.join("books")).unwrap();
        let url = Some("https://x/s".to_string());
        let story = |chapters| Meta { title: "S".into(), chapters, ..Default::default() };
        let id = lib.add(Incoming::from_parts(b"a".to_vec(), "txt", url.clone(), story(10))).unwrap();
        lib.set_progress(id, 9, 5, 1.0).unwrap();
        lib.add(Incoming::from_parts(b"ab".to_vec(), "txt", url.clone(), story(20))).unwrap();
        assert_eq!(lib.list().unwrap()[0].progress, 0.5, "10 new chapters of 20 are unread");

        // An update that lands after the story was deleted is dropped.
        let mut late = Incoming::from_parts(b"abc".to_vec(), "txt", url.clone(), story(21));
        late.started = Some(0);
        lib.remove(id).unwrap();
        assert!(lib.add(late).is_err());
        assert!(lib.list().unwrap().is_empty());
        // Downloading it again on purpose, later, works.
        let mut again = Incoming::from_parts(b"abc".to_vec(), "txt", url, story(21));
        again.started = Some(i64::MAX);
        assert!(lib.add(again).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn importing_the_same_file_twice_keeps_one_story() {
        let dir = std::env::temp_dir().join(format!("fander-dup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("books")).unwrap();
        let lib = Library::open(&dir.join("t.db"), dir.join("books")).unwrap();
        let doc = book::Document { title: "Same".into(), ..Default::default() };
        let a = lib.add(Incoming::new(b"one".to_vec(), "txt", None, &doc)).unwrap();
        lib.set_progress(a, 2, 3, 0.4).unwrap();
        let b = lib.add(Incoming::new(b"one".to_vec(), "txt", None, &doc)).unwrap();
        let other = lib.add(Incoming::new(b"two".to_vec(), "txt", None, &doc)).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, other, "a different file with the same title is another story");
        let list = lib.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list.iter().find(|e| e.id == a).unwrap().chapter, 2, "reading position kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn newest_opened_or_added_comes_first() {
        let dir = std::env::temp_dir().join(format!("fander-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lib = Library::open(&dir.join("t.db"), dir.join("books")).unwrap();
        let import = |name: &str| {
            let path = dir.join(format!("{name}.txt"));
            std::fs::write(&path, name).unwrap();
            lib.add(Incoming::from_file(&path).unwrap()).unwrap()
        };
        let at = |id: i64, added: i64, opened: Option<i64>| {
            lib.db.execute("UPDATE books SET added=?1, opened=?2 WHERE id=?3", params![added, opened, id]).unwrap();
        };
        let order = || lib.list().unwrap().iter().map(|e| e.id).collect::<Vec<_>>();
        let (a, b) = (import("a"), import("b"));

        at(a, 100, Some(200));
        at(b, 300, None);
        assert_eq!(order(), [b, a], "imported after the other was opened");
        at(a, 100, Some(400));
        assert_eq!(order(), [a, b], "opened after the import");
        assert_eq!(import("b"), b);
        assert_eq!(order(), [b, a], "imported again");

        // An update by URL keeps the story's place.
        let url = || Incoming::from_parts(b"u".to_vec(), "txt", Some("https://x/u".into()), Meta::default());
        let u = lib.add(url()).unwrap();
        at(u, 50, None);
        lib.add(url()).unwrap();
        assert_eq!(order().last(), Some(&u));
        // Received by sync with an older reading position: placed by that, not by its arrival.
        lib.set_synced(b, Some(1), Some((0, 0, 0.5, 10))).unwrap();
        assert_eq!(order(), [a, u, b]);
        // Received unread: placed by the other device's file time, below what was read here.
        let p = lib.add(Incoming::from_parts(b"p".to_vec(), "txt", Some("https://x/p".into()), Meta::default())).unwrap();
        lib.set_synced(p, Some(20), None).unwrap();
        assert_eq!(order(), [a, u, p, b]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn books_synced_before_take_their_file_time_once() {
        let dir = std::env::temp_dir().join(format!("fander-repair-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("t.db");
        let (local, synced) = {
            let lib = Library::open(&db, dir.join("books")).unwrap();
            let add = |u: &str| lib.add(Incoming::from_parts(u.as_bytes().to_vec(), "txt", Some(u.into()), Meta::default())).unwrap();
            let (local, synced) = (add("https://x/l"), add("https://x/s"));
            lib.db.execute("UPDATE books SET added=1000, updated=1500 WHERE id=?1", [local]).unwrap();
            lib.db.execute("UPDATE books SET added=5000, updated=200 WHERE id=?1", [synced]).unwrap(); // arrived at 5000, file from 200
            (local, synced)
        };
        for _ in 0..2 {
            let lib = Library::open(&db, dir.join("books")).unwrap();
            let added = |id: i64| lib.db.query_row("SELECT added FROM books WHERE id=?1", [id], |r| r.get::<_, i64>(0)).unwrap();
            assert_eq!((added(local), added(synced)), (1000, 200));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn add_update_progress_remove() {
        let dir = std::env::temp_dir().join(format!("fander-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lib = Library::open(&dir.join("t.db"), dir.join("books")).unwrap();
        let doc = book::Document { title: "A/B".into(), tags: vec!["Fluff".into(), "Angst".into()], ..Default::default() };
        let mk = || Incoming::new(b"one".to_vec(), "txt", Some("https://x/1".into()), &doc);

        let id = lib.add(mk()).unwrap();
        lib.set_progress(id, 3, 7, 0.42).unwrap();
        assert_eq!(lib.add(mk()).unwrap(), id, "same URL updates in place");
        assert_eq!(lib.find_by_url(" https://x/1 ").unwrap(), Some(id));
        let all = lib.list().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].chapter, all[0].block, all[0].progress), (3, 7, 0.42));
        assert_eq!(all[0].meta.tags, ["Fluff", "Angst"]);
        assert!(all[0].path.exists());

        // Reopening runs the migrations again without failing.
        drop(lib);
        let lib = Library::open(&dir.join("t.db"), dir.join("books")).unwrap();
        lib.set_setting("k", "v").unwrap();
        assert_eq!(lib.setting("k").as_deref(), Some("v"));
        // Groups: a book in two groups, a list's group found again by its link, deleting a book or a group.
        let mine = lib.create_group(" Favourites ", None).unwrap();
        let list = lib.create_group("Yuletide", Some("https://archiveofourown.org/collections/yuletide")).unwrap();
        assert_eq!(lib.create_group("Other name", Some("https://archiveofourown.org/collections/yuletide")).unwrap(), list);
        assert!(lib.create_group("  ", None).is_err());
        lib.add_to_group(mine, id).unwrap();
        lib.add_to_group(mine, id).unwrap();
        lib.add_to_group(list, id).unwrap();
        lib.rename_group(mine, "Faves").unwrap();
        let groups = lib.groups().unwrap();
        assert_eq!(groups.iter().map(|g| (g.name.as_str(), g.books.clone())).collect::<Vec<_>>(), [("Faves", vec![id]), ("Yuletide", vec![id])]);
        lib.remove_from_group(list, id).unwrap();
        lib.delete_group(mine).unwrap();
        assert_eq!(lib.groups().unwrap().len(), 1);
        lib.add_to_group(list, id).unwrap();

        lib.remove(id).unwrap();
        assert!(lib.list().unwrap().is_empty());
        assert!(lib.groups().unwrap()[0].books.is_empty(), "deleting a book takes it out of its groups");
        assert!(!all[0].path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
