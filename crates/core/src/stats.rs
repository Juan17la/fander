//! Reading time and the yearly Rewind. The readers log time while the user reads
//! (`Library::log_reading`); each device keeps its own rows, so sync can merge logs without
//! counting anything twice. Stories deleted later still count: their title and tags are
//! kept in `read_meta`.

use crate::library::{Library, split_tags, sync_key};
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

pub(crate) const SCHEMA: &str = "
    -- Seconds read per device, story and local hour ('2026-03-14 21').
    CREATE TABLE IF NOT EXISTS reading(device TEXT NOT NULL, key TEXT NOT NULL, hour TEXT NOT NULL,
        seconds INTEGER NOT NULL, PRIMARY KEY(device, key, hour));
    CREATE TABLE IF NOT EXISTS read_meta(key TEXT PRIMARY KEY, title TEXT NOT NULL, author TEXT NOT NULL,
        fandoms TEXT NOT NULL, tags TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS finished(key TEXT PRIMARY KEY, at INTEGER NOT NULL);";

/// Everything a device knows about reading time, for sync.
#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
pub struct ReadingLog {
    /// (device, key, hour, seconds)
    pub reading: Vec<(String, String, String, i64)>,
    /// (key, title, author, fandoms, tags) with lists joined as in `books`.
    pub meta: Vec<(String, String, String, String, String)>,
    /// (key, when finished)
    pub finished: Vec<(String, i64)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StoryTime {
    pub title: String,
    pub author: String,
    pub fandom: String,
    pub seconds: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct YearStats {
    pub year: i32,
    pub seconds: i64,
    /// Days with any reading, and the longest run of them in a row.
    pub days: i64,
    pub streak: i64,
    /// Most read first.
    pub stories: Vec<StoryTime>,
    /// Stories read to the end this year.
    pub finished: i64,
    /// (name, seconds), most read first.
    pub fandoms: Vec<(String, i64)>,
    /// Relationship tags, and all the others.
    pub ships: Vec<(String, i64)>,
    pub tags: Vec<(String, i64)>,
    pub authors: Vec<(String, i64)>,
    /// Seconds per month (12) and per hour of the day (24).
    pub months: Vec<i64>,
    pub hours: Vec<i64>,
    /// The day read the most ("2026-03-14") and how long.
    pub best_day: (String, i64),
}

fn split(s: &str) -> Vec<String> {
    s.split('\u{1f}').filter(|t| !t.is_empty()).map(str::to_string).collect()
}

/// Adds `secs` to `name`, remembering the order names first appear in.
fn add(v: &mut Vec<(String, i64)>, name: &str, secs: i64) {
    match v.iter_mut().find(|(n, _)| n == name) {
        Some(e) => e.1 += secs,
        None if !name.is_empty() => v.push((name.to_string(), secs)),
        None => {}
    }
}

/// Most time first; ties keep first-seen order (a crossover's main fandom is listed first).
fn ranked(mut v: Vec<(String, i64)>) -> Vec<(String, i64)> {
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

/// Days since 1970-01-01 for "YYYY-MM-DD" (Howard Hinnant's days_from_civil).
fn day_number(date: &str) -> Option<i64> {
    let mut it = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    Some(era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468)
}

impl Library {
    /// This device's id in the reading log, made on first use.
    fn device_id(&self) -> Result<String> {
        if let Some(id) = self.setting("device_id") {
            return Ok(id);
        }
        use std::hash::{BuildHasher, Hasher};
        let id = format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish());
        self.set_setting("device_id", &id)?;
        Ok(id)
    }

    /// Adds `seconds` of reading `id` to the current local hour. The readers call it every
    /// half minute while the user is reading (scrolling recently, or listening).
    pub fn log_reading(&self, id: i64, seconds: i64) -> Result<()> {
        let row: Option<(Option<String>, String)> =
            self.db.query_row("SELECT source_url, file FROM books WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let Some((url, file)) = row else { return Ok(()) };
        let bytes = if url.is_none() { std::fs::read(self.books_dir().join(file)).unwrap_or_default() } else { vec![] };
        let key = sync_key(url.as_deref(), &bytes);
        let device = self.device_id()?;
        self.db.execute(
            "INSERT INTO reading VALUES (?1, ?2, strftime('%Y-%m-%d %H', 'now', 'localtime'), ?3)
             ON CONFLICT(device, key, hour) DO UPDATE SET seconds = seconds + excluded.seconds",
            params![device, key, seconds],
        )?;
        self.db.execute("INSERT OR REPLACE INTO read_meta SELECT ?1, title, author, fandoms, tags FROM books WHERE id=?2", params![key, id])?;
        self.db.execute("INSERT OR IGNORE INTO finished SELECT ?1, unixepoch() FROM books WHERE id=?2 AND progress >= 0.98", params![key, id])?;
        Ok(())
    }

    pub fn reading_log(&self) -> Result<ReadingLog> {
        let mut log = ReadingLog::default();
        let mut s = self.db.prepare("SELECT device, key, hour, seconds FROM reading")?;
        log.reading = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut s = self.db.prepare("SELECT key, title, author, fandoms, tags FROM read_meta")?;
        log.meta = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut s = self.db.prepare("SELECT key, at FROM finished")?;
        log.finished = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(log)
    }

    /// Takes in another device's log. A device's own rows only grow, so the larger count wins
    /// and merging twice changes nothing.
    pub fn merge_reading_log(&self, log: &ReadingLog) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        for (device, key, hour, seconds) in &log.reading {
            tx.execute(
                "INSERT INTO reading VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(device, key, hour) DO UPDATE SET seconds = max(seconds, excluded.seconds)",
                params![device, key, hour, seconds],
            )?;
        }
        for (key, title, author, fandoms, tags) in &log.meta {
            tx.execute("INSERT OR IGNORE INTO read_meta VALUES (?1, ?2, ?3, ?4, ?5)", params![key, title, author, fandoms, tags])?;
        }
        for (key, at) in &log.finished {
            tx.execute("INSERT INTO finished VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET at = min(at, excluded.at)", params![key, at])?;
        }
        Ok(tx.commit()?)
    }

    /// Years with any reading, newest first.
    pub fn reading_years(&self) -> Result<Vec<i32>> {
        let mut s = self.db.prepare("SELECT DISTINCT CAST(substr(hour, 1, 4) AS INTEGER) y FROM reading ORDER BY y DESC")?;
        Ok(s.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn year_stats(&self, year: i32) -> Result<YearStats> {
        let meta: HashMap<String, (String, String, Vec<String>, Vec<String>)> = {
            let mut s = self.db.prepare("SELECT key, title, author, fandoms, tags FROM read_meta")?;
            s.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, split(&r.get::<_, String>(3)?), split(&r.get::<_, String>(4)?)))))?
                .collect::<rusqlite::Result<_>>()?
        };
        let mut st = YearStats { year, months: vec![0; 12], hours: vec![0; 24], ..Default::default() };
        let (mut per_story, mut per_day) = (HashMap::<String, i64>::new(), HashMap::<String, i64>::new());
        let mut s = self.db.prepare("SELECT key, hour, SUM(seconds) FROM reading WHERE hour LIKE ?1 GROUP BY key, hour")?;
        let rows = s.query_map([format!("{year:04}-%")], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
        for row in rows {
            let (key, hour, secs) = row?;
            st.seconds += secs;
            *per_story.entry(key).or_default() += secs;
            *per_day.entry(hour[..10].to_string()).or_default() += secs;
            if let (Ok(m), Ok(h)) = (hour[5..7].parse::<usize>(), hour[11..13].parse::<usize>()) {
                st.months[(m - 1).min(11)] += secs;
                st.hours[h.min(23)] += secs;
            }
        }
        // Most read story first, so its fandoms and tags win ties.
        let mut read: Vec<_> = per_story
            .iter()
            .map(|(key, &secs)| (meta.get(key).cloned().unwrap_or_else(|| (key.clone(), String::new(), vec![], vec![])), secs))
            .collect();
        read.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.0.cmp(&b.0.0)));
        let (mut fandoms, mut ships, mut tags, mut authors) = (vec![], vec![], vec![], vec![]);
        for ((title, author, f, t), secs) in read {
            f.iter().for_each(|x| add(&mut fandoms, x, secs));
            // Story by story: only the order of a story's own tags tells its ships apart.
            let (rels, rest) = split_tags(&t);
            rels.iter().for_each(|x| add(&mut ships, x, secs));
            rest.iter().for_each(|x| add(&mut tags, x, secs));
            add(&mut authors, &author, secs);
            st.stories.push(StoryTime { title, author, fandom: f.first().cloned().unwrap_or_default(), seconds: secs });
        }
        (st.fandoms, st.ships, st.tags, st.authors) = (ranked(fandoms), ranked(ships), ranked(tags), ranked(authors));
        st.days = per_day.len() as i64;
        st.best_day = per_day.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(d, s)| (d.clone(), *s)).unwrap_or_default();
        let days: BTreeSet<i64> = per_day.keys().filter_map(|d| day_number(d)).collect();
        let mut run = 0;
        let mut prev = None;
        for d in days {
            run = if prev == Some(d - 1) { run + 1 } else { 1 };
            st.streak = st.streak.max(run);
            prev = Some(d);
        }
        st.finished = self.db.query_row(
            "SELECT COUNT(*) FROM finished WHERE strftime('%Y', at, 'unixepoch', 'localtime') = ?1",
            [format!("{year:04}")],
            |r| r.get(0),
        )?;
        Ok(st)
    }

    /// The year whose Rewind can be played now: last year, on 1 January only, if anything was read.
    pub fn rewind_year(&self) -> Result<Option<i32>> {
        let (day, year) = self.today()?;
        self.rewind_year_at(day, year)
    }

    /// The year whose Rewind to open by itself now: [`Self::rewind_year`], once.
    pub fn rewind_due(&self) -> Result<Option<i32>> {
        let (day, year) = self.today()?;
        self.rewind_due_at(day, year)
    }

    /// (day of the year, 1 = 1 January; year), local time.
    fn today(&self) -> Result<(i32, i32)> {
        Ok(self.db.query_row("SELECT CAST(strftime('%j', 'now', 'localtime') AS INTEGER), CAST(strftime('%Y', 'now', 'localtime') AS INTEGER)", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?)
    }

    fn rewind_year_at(&self, day: i32, year: i32) -> Result<Option<i32>> {
        let last = year - 1;
        Ok((day == 1 && self.reading_years()?.contains(&last)).then_some(last))
    }

    fn rewind_due_at(&self, day: i32, year: i32) -> Result<Option<i32>> {
        let seen = self.setting("rewind_shown").and_then(|s| s.parse::<i32>().ok());
        Ok(self.rewind_year_at(day, year)?.filter(|y| seen != Some(*y)))
    }

    /// The current year in local time.
    pub fn this_year(&self) -> Result<i32> {
        Ok(self.db.query_row("SELECT CAST(strftime('%Y', 'now', 'localtime') AS INTEGER)", [], |r| r.get(0))?)
    }

    /// Called when January's Rewind opened by itself (not when played from Your reading).
    pub fn mark_rewind_seen(&self, year: i32) -> Result<()> {
        self.set_setting("rewind_shown", &year.to_string())
    }
}

/// One card of Rewind (and of the "Your reading" page), worded once for both apps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Slide {
    pub kicker: String,
    pub big: String,
    pub caption: String,
    /// Ranked rows: (name, how long).
    pub list: Vec<(String, String)>,
    /// A small bar chart: (label, 0..=1).
    pub bars: Vec<(String, f32)>,
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// "45 minutes", "1 hour", "73 hours".
pub fn long_duration(secs: i64) -> String {
    let mins = (secs + 30) / 60;
    match mins {
        0..=59 => format!("{mins} minute{}", if mins == 1 { "" } else { "s" }),
        _ => {
            let h = (mins + 30) / 60;
            format!("{h} hour{}", if h == 1 { "" } else { "s" })
        }
    }
}

/// "45m", "3h 20m".
pub fn short_duration(secs: i64) -> String {
    let mins = (secs + 30) / 60;
    if mins < 60 { format!("{mins}m") } else { format!("{}h {:02}m", mins / 60, mins % 60) }
}

fn clock(h: usize) -> String {
    match h % 24 {
        0 => "midnight".into(),
        12 => "noon".into(),
        h if h < 12 => format!("{h} AM"),
        h => format!("{} PM", h - 12),
    }
}

fn top(v: &[(String, i64)], n: usize) -> Vec<(String, String)> {
    v.iter().take(n).map(|(k, s)| (k.clone(), short_duration(*s))).collect()
}

/// The cards for `st`. `rewind` adds the opening and closing cards of the yearly Rewind.
pub fn slides(st: &YearStats, rewind: bool) -> Vec<Slide> {
    let y = st.year;
    let mut out = vec![];
    if rewind {
        out.push(Slide { kicker: "Fander Rewind".into(), big: y.to_string(), caption: "Your year in stories. Tap to begin.".into(), ..Default::default() });
    }
    if st.seconds < 60 {
        out.push(Slide {
            kicker: "Nothing yet".into(),
            big: "Start reading".into(),
            caption: "Time spent in the reader shows up here: your top stories, fandoms and tags.".into(),
            ..Default::default()
        });
        return out;
    }
    out.push(Slide {
        kicker: "You spent".into(),
        big: long_duration(st.seconds),
        caption: format!("reading stories in {y}, on {} different day{}.", st.days, if st.days == 1 { "" } else { "s" }),
        ..Default::default()
    });
    if let Some(s) = st.stories.first() {
        let by = [format!("by {}", s.author), s.fandom.clone()].into_iter().filter(|x| x != "by " && !x.is_empty()).collect::<Vec<_>>().join(" · ");
        out.push(Slide {
            kicker: "Your most read story".into(),
            big: s.title.clone(),
            caption: format!("{by}{}{} together.", if by.is_empty() { "" } else { ". " }, long_duration(s.seconds)),
            list: st.stories.iter().take(5).map(|s| (s.title.clone(), short_duration(s.seconds))).collect(),
            ..Default::default()
        });
    }
    if let Some((f, secs)) = st.fandoms.first() {
        out.push(Slide {
            kicker: "Your fandom of the year".into(),
            big: f.clone(),
            caption: format!("{}% of your reading time.", secs * 100 / st.seconds.max(1)),
            list: top(&st.fandoms, 5),
            ..Default::default()
        });
    }
    // AO3 relationship tags ("A/B" romance, "A & B" friendship) get their own card.
    if let Some((ship, secs)) = st.ships.first() {
        out.push(Slide {
            kicker: "Your ship of the year".into(),
            big: ship.clone(),
            caption: format!("{} with them.", long_duration(*secs)),
            list: top(&st.ships, 5),
            ..Default::default()
        });
    }
    if !st.tags.is_empty() {
        let names: Vec<&str> = st.tags.iter().take(3).map(|t| t.0.as_str()).collect();
        let big = match names.as_slice() {
            [a] => a.to_string(),
            [a, b] => format!("{a} & {b}"),
            [a, b, c, ..] => format!("{a}, {b} & {c}"),
            [] => String::new(),
        };
        out.push(Slide { kicker: "Your year was all about".into(), big, caption: "The tags you spent the most time in.".into(), list: top(&st.tags, 8), ..Default::default() });
    }
    if let Some((a, secs)) = st.authors.first() {
        out.push(Slide {
            kicker: "The author you read most".into(),
            big: a.clone(),
            caption: format!("{} of their words.", long_duration(*secs)),
            list: top(&st.authors, 5),
            ..Default::default()
        });
    }
    // The 4-hour window (wrapping past midnight) with the most reading; on ties, one that starts at an hour read in.
    let hour = |h: usize| st.hours.get(h % 24).copied().unwrap_or(0);
    let start = (0..24).max_by_key(|&h| ((0..4).map(|i| hour(h + i)).sum::<i64>(), hour(h), std::cmp::Reverse(h))).unwrap_or(0);
    let persona = match start {
        5..=8 => "Early bird",
        9..=12 => "Morning reader",
        13..=16 => "Afternoon reader",
        17..=20 => "Evening reader",
        _ => "Night owl",
    };
    let max_month = *st.months.iter().max().unwrap_or(&1).max(&1) as f32;
    let best_month = (0..12).max_by_key(|&m| (st.months.get(m).copied().unwrap_or(0), std::cmp::Reverse(m))).unwrap_or(0);
    out.push(Slide {
        kicker: "You're a".into(),
        big: persona.into(),
        caption: format!("Most of your reading happened between {} and {}. Your biggest month was {}.", clock(start), clock(start + 4), MONTHS[best_month]),
        bars: MONTHS.iter().zip(&st.months).map(|(m, &s)| (m[..3].to_string(), s as f32 / max_month)).collect(),
        ..Default::default()
    });
    let (date, secs) = &st.best_day;
    let day = date.get(5..7).and_then(|m| m.parse::<usize>().ok()).zip(date.get(8..10).and_then(|d| d.parse::<u32>().ok()));
    out.push(Slide {
        kicker: "Your longest streak".into(),
        big: format!("{} day{}", st.streak, if st.streak == 1 { "" } else { "s" }),
        caption: match day {
            Some((m, d)) if (1..=12).contains(&m) => format!("in a row. Your biggest day was {} {d}, with {}.", MONTHS[m - 1], long_duration(*secs)),
            _ => "in a row.".into(),
        },
        ..Default::default()
    });
    if st.finished > 0 {
        out.push(Slide {
            kicker: "You finished".into(),
            big: format!("{} stor{}", st.finished, if st.finished == 1 { "y" } else { "ies" }),
            caption: "read all the way to the last chapter.".into(),
            ..Default::default()
        });
    }
    if rewind {
        out.push(Slide {
            kicker: format!("That was your {y}"),
            big: format!("{} stor{}", st.stories.len(), if st.stories.len() == 1 { "y" } else { "ies" }),
            caption: format!("{} of reading. See you next year.", long_duration(st.seconds)),
            ..Default::default()
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Incoming, Meta};

    #[test]
    fn logs_merges_and_sums_a_year() {
        let dir = std::env::temp_dir().join(format!("fander-stats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let open = |n: &str| Library::open(&dir.join(format!("{n}.db")), dir.join(n)).unwrap();
        let (a, b) = (open("a"), open("b"));
        let meta = |t: &str, f: &str| Meta { title: t.into(), author: "Rifat".into(), fandoms: vec![f.into(), "Highschool DxD".into()], tags: ["A/B", "Hurt/Comfort", "Fluff", "Action/Adventure"].map(String::from).to_vec(), ..Default::default() };
        let x = a.add(Incoming::from_parts(b"x".to_vec(), "txt", Some("https://x/1".into()), meta("X", "Naruto"))).unwrap();
        a.log_reading(x, 30).unwrap();
        a.log_reading(x, 30).unwrap();
        a.set_progress(x, 9, 0, 1.0).unwrap();
        a.log_reading(x, 30).unwrap();
        let y = b.add(Incoming::from_parts(b"y".to_vec(), "txt", Some("https://x/2".into()), meta("Y", "Bleach"))).unwrap();
        b.log_reading(y, 60).unwrap();

        // Merging both ways, twice, counts each device's time once; deleted stories still count.
        for _ in 0..2 {
            b.merge_reading_log(&a.reading_log().unwrap()).unwrap();
            a.merge_reading_log(&b.reading_log().unwrap()).unwrap();
        }
        a.remove(x).unwrap();
        let year = a.reading_years().unwrap()[0];
        let s = a.year_stats(year).unwrap();
        assert_eq!(s, b.year_stats(year).unwrap());
        assert_eq!(s.seconds, 150);
        assert_eq!((s.stories[0].title.as_str(), s.stories[0].seconds), ("X", 90));
        assert_eq!(s.fandoms, [("Highschool DxD".to_string(), 150), ("Naruto".to_string(), 90), ("Bleach".to_string(), 60)]);
        // Crossovers: a tie goes to the fandom listed first, not the alphabet.
        let mut tie = vec![];
        add(&mut tie, "Naruto", 5);
        add(&mut tie, "Highschool DxD", 5);
        assert_eq!(ranked(tie)[0].0, "Naruto");
        // A slash alone doesn't make a ship.
        assert_eq!(s.ships, [("A/B".to_string(), 150)]);
        assert_eq!(s.tags, ["Hurt/Comfort", "Fluff", "Action/Adventure"].map(|t| (t.to_string(), 150)));
        assert_eq!((s.days, s.streak, s.finished), (1, 1, 1));
        assert_eq!(s.months.iter().sum::<i64>(), 150);
        assert!(a.year_stats(year - 1).unwrap().stories.is_empty());

        let cards = slides(&s, true);
        assert_eq!(cards[1].big, "3 minutes");
        assert_eq!(cards[2].big, "X");
        assert_eq!((cards[4].big.as_str(), cards[5].big.as_str()), ("A/B", "Hurt/Comfort, Fluff & Action/Adventure"));
        let ships = YearStats { seconds: 600, ships: vec![("A/B".into(), 600), ("C & D".into(), 60)], tags: vec![("Fluff".into(), 600)], ..Default::default() };
        let mut hours = vec![0; 24];
        (hours[13], hours[14]) = (59, 18);
        let when = slides(&YearStats { seconds: 77, hours, months: vec![0; 12], ..Default::default() }, false);
        assert!(when.iter().any(|c| c.big == "Afternoon reader" && c.caption.contains("between 1 PM and 5 PM")));
        let ship_cards = slides(&ships, false);
        let ship = ship_cards.iter().find(|c| c.kicker == "Your ship of the year").unwrap();
        assert_eq!((ship.big.as_str(), ship.list.len()), ("A/B", 2));
        assert_eq!(ship_cards.iter().find(|c| c.kicker == "Your year was all about").unwrap().big, "Fluff");
        assert!(cards.iter().any(|c| c.big == "1 story"));
        assert_eq!(slides(&YearStats::default(), false)[0].kicker, "Nothing yet");
        assert_eq!((short_duration(12_000), long_duration(3600)), ("3h 20m".to_string(), "1 hour".to_string()));

        // On 1 January it shows once; other days never.
        assert_eq!(a.rewind_due_at(1, year + 1).unwrap(), Some(year));
        assert_eq!(a.rewind_due_at(2, year + 1).unwrap(), None);
        a.mark_rewind_seen(year).unwrap();
        assert_eq!(a.rewind_due_at(1, year + 1).unwrap(), None);
        // The button can still play it on 1 January, after it opened by itself; never on other days or for unread years.
        assert_eq!(a.rewind_year_at(1, year + 1).unwrap(), Some(year));
        assert_eq!(a.rewind_year_at(2, year + 1).unwrap(), None);
        assert_eq!(a.rewind_year_at(340, year).unwrap(), None);
        assert_eq!(a.rewind_year_at(1, year + 5).unwrap(), None);
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_number("2024-03-01").unwrap() - day_number("2024-02-28").unwrap(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
