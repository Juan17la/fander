//! Downloading stories. Runs on the user's machine with their own IP (and AO3
//! session cookie, if they set one), so no backend is involved.

use anyhow::{Context, Result, anyhow, bail};
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use ureq::Agent;

/// The app's real name, never a browser's: measured on AO3, the same search took 0.5 s with this and
/// 7-50 s (or HTTP 429) posing as Firefox, which lands in its queue for suspected bots.
const USER_AGENT: &str = concat!("fander/", env!("CARGO_PKG_VERSION"), " (reader app)");
const MAX_BOOK_BYTES: u64 = 256 * 1024 * 1024;

/// A site running the Archive's software (OTW Archive): same pages, own address and rating ids.
#[derive(Debug, PartialEq)]
pub struct Otw {
    name: &'static str,
    home: &'static str,
    /// Where story files are served from (AO3 redirects there; asking directly saves a request).
    downloads: &'static str,
    /// Search ids of `RATINGS`.
    ratings: [&'static str; 4],
}

const AO3: Otw = Otw {
    name: "Archive of Our Own",
    home: "https://archiveofourown.org",
    downloads: "https://download.archiveofourown.org",
    ratings: ["10", "11", "12", "13"],
};
const SQUIDGE: Otw = Otw {
    name: "SquidgeWorld",
    home: "https://squidgeworld.org",
    downloads: "https://squidgeworld.org",
    ratings: ["1063754178", "1063754177", "1063754176", "1063754175"],
};

#[derive(Debug, PartialEq)]
pub enum Site {
    /// Work id on AO3 or a site running its software.
    Otw(&'static Otw, u64),
    /// Wattpad story id.
    Wattpad(u64),
    /// Anything else goes through FicHub (FanFiction.net, SpaceBattles, Royal Road...).
    FicHub,
}

pub fn detect(url: &str) -> Result<Site> {
    let url = url.trim();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        bail!("Not a URL: {url}");
    }
    let id_after = |marker: &str| -> Option<u64> { url.split_once(marker)?.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok() };
    for (host, site) in [("archiveofourown.org", &AO3), ("ao3.org", &AO3), ("squidgeworld.org", &SQUIDGE)] {
        if url.contains(host) {
            let id = id_after("/works/").ok_or_else(|| anyhow!("{} link has no /works/<id>: {url}", site.name))?;
            return Ok(Site::Otw(site, id));
        }
    }
    if url.contains("wattpad.com") {
        let id = id_after("/story/").ok_or_else(|| anyhow!("That is a link to one Wattpad chapter. Use the story's own page (wattpad.com/story/…)."))?;
        return Ok(Site::Wattpad(id));
    }
    Ok(Site::FicHub)
}

/// What the Download page shows before downloading.
#[derive(Debug, Clone, Default)]
pub struct StoryInfo {
    pub url: String,
    pub site: String,
    pub title: String,
    pub author: String,
    /// Plain text.
    pub summary: String,
    pub fandoms: Vec<String>,
    /// Relationships first, then characters/freeform tags.
    pub tags: Vec<String>,
    pub rating: String,
    pub words: u64,
    /// As the site shows it, e.g. "12/?" or "122".
    pub chapters: String,
    /// "Complete" or "In progress" (empty if unknown).
    pub status: String,
    /// FicHub's EPUB. Empty for the other sites: their stories are saved as HTML.
    download_url: String,
}

/// One shared agent: keeps connections (and TLS) alive between lookup, download and search.
fn agent() -> Agent {
    static AGENT: std::sync::OnceLock<Agent> = std::sync::OnceLock::new();
    AGENT
        .get_or_init(|| {
            Agent::config_builder()
                .http_status_as_error(false)
                .timeout_connect(Some(Duration::from_secs(20)))
                .timeout_global(Some(Duration::from_secs(300)))
                .build()
                .into()
        })
        .clone()
}

/// Looks a story up without saving it. AO3-style sites answer with the whole story, details
/// included, so `download` right after costs no second request.
pub fn fetch_info(url: &str, ao3_cookie: Option<&str>) -> Result<StoryInfo> {
    let url = url.trim();
    match detect(url)? {
        Site::Otw(site, id) => {
            let mut info = parse_otw_story(&otw_story(site, id, ao3_cookie)?);
            info.site = site.name.into();
            info.url = format!("{}/works/{id}", site.home);
            Ok(info)
        }
        Site::Wattpad(id) => Ok(wattpad_info(&wattpad_story(id)?)),
        Site::FicHub => {
            let mut resp = agent()
                .get("https://fichub.net/api/v0/epub")
                .query("q", url)
                .header("User-Agent", USER_AGENT)
                .call()
                .context("FicHub unreachable")?;
            let json: serde_json::Value = serde_json::from_str(&resp.body_mut().read_to_string()?)
                .context("FicHub returned something that is not JSON")?;
            let mut info = parse_fichub(&json)?;
            info.url = url.to_string();
            Ok(info)
        }
    }
}

impl StoryInfo {
    /// File type `download` returns: "epub" from FicHub, "html" from the other sites.
    pub fn format(&self) -> &'static str {
        if self.download_url.is_empty() { "html" } else { "epub" }
    }
}

/// Downloads the book a `fetch_info` result points to, in `info.format()`.
pub fn download(info: &StoryInfo, ao3_cookie: Option<&str>) -> Result<Vec<u8>> {
    match detect(&info.url)? {
        Site::Otw(site, id) => Ok(otw_story(site, id, ao3_cookie)?.into_bytes()),
        Site::Wattpad(id) => {
            let story = wattpad_story(id)?;
            let zip = get(&agent(), &format!("https://www.wattpad.com/apiv2/?m=storytext&group_id={id}&output=zip"), None)?;
            ensure_zip(&zip)?;
            Ok(wattpad_html(&story, &zip)?.into_bytes())
        }
        Site::FicHub => {
            let bytes = get(&agent(), &info.download_url, None)?;
            ensure_zip(&bytes)?;
            Ok(bytes)
        }
    }
}

/// A story's HTML download: its details (`#preface`) and every chapter (`#chapters`).
fn otw_story(site: &Otw, id: u64, ao3_cookie: Option<&str>) -> Result<String> {
    page(&format!("{}/downloads/{id}/fander.html", site.downloads), ao3_cookie, "id=\"chapters\"")
        .with_context(|| format!("Couldn't get work {id} from {}. If it is restricted to logged-in users, add your AO3 session in Settings", site.name))
}

fn parse_otw_story(page: &str) -> StoryInfo {
    use scraper::{ElementRef, Html, Selector};
    let doc = Html::parse_document(page);
    let sel = |s: &str| Selector::parse(s).unwrap();
    let clean = |e: ElementRef| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut info = StoryInfo {
        title: doc.select(&sel("#preface h1")).next().map(clean).unwrap_or_default(),
        author: doc.select(&sel("#preface .byline a[rel=author]")).map(clean).collect::<Vec<_>>().join(", "),
        ..Default::default()
    };
    // "Summary" and "Notes" are the same markup: only the paragraph before the quote names them.
    if let Some(quote) = doc.select(&sel("#preface .meta > p + blockquote")).next()
        && quote.prev_siblings().filter_map(ElementRef::wrap).next().is_some_and(|p| clean(p) == "Summary")
    {
        info.summary = crate::book::parse_html(&quote.inner_html()).into_iter().map(|b| b.text).collect::<Vec<_>>().join("\n\n");
    }
    for dt in doc.select(&sel("#preface dl.tags dt")) {
        let Some(dd) = dt.next_siblings().filter_map(ElementRef::wrap).next() else { continue };
        let values = || dd.select(&sel("a")).map(clean).collect::<Vec<_>>();
        // Labels are singular or plural, depending on the count.
        match clean(dt).trim_end_matches(':').trim_end_matches('s') {
            "Rating" => info.rating = values().join(", "),
            "Fandom" => info.fandoms = values(),
            "Relationship" | "Character" | "Additional Tag" => info.tags.extend(values()),
            "Stat" => {
                let stats = clean(dd);
                let after = |label: &str| stats.split_once(label).and_then(|(_, v)| v.split_whitespace().next()).unwrap_or("").to_string();
                info.words = after("Words:").replace(',', "").parse().unwrap_or(0);
                info.chapters = after("Chapters:");
                info.status = status_of(&info.chapters).into();
            }
            _ => {}
        }
    }
    info
}

/// From a chapter count such as "12/?" or "5/5".
fn status_of(chapters: &str) -> &'static str {
    match chapters.split_once('/') {
        Some((done, total)) if done.trim() == total.trim() => "Complete",
        Some(_) => "In progress",
        None => "",
    }
}

/// Wattpad's description of a story, with its list of chapters.
fn wattpad_story(id: u64) -> Result<serde_json::Value> {
    let url = format!("https://www.wattpad.com/api/v3/stories/{id}?fields={WATTPAD_FIELDS},parts(id,title,draft)");
    Ok(serde_json::from_str(&page(&url, None, "\"parts\"")?)?)
}

const WATTPAD_FIELDS: &str = "id,title,user(name),description,completed,numParts,length,tags,mature,isPaywalled";

fn wattpad_info(s: &serde_json::Value) -> StoryInfo {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or("").trim().to_string();
    StoryInfo {
        url: format!("https://www.wattpad.com/story/{}", text(&s["id"])),
        site: "Wattpad".into(),
        title: text(&s["title"]),
        author: text(&s["user"]["name"]),
        // Writers space these with stray blank lines: one paragraph per line of text.
        summary: text(&s["description"]).lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n\n"),
        fandoms: vec![],
        tags: s["tags"].as_array().into_iter().flatten().map(text).collect(),
        rating: if s["mature"] == true { "Mature".into() } else { String::new() },
        // Wattpad only gives the length in characters; the real count is taken from the download.
        words: s["length"].as_u64().unwrap_or(0) / 6,
        chapters: s["numParts"].as_u64().or(s["parts"].as_array().map(|p| p.len() as u64)).unwrap_or(0).to_string(),
        status: if s["completed"] == true { "Complete" } else { "In progress" }.into(),
        download_url: String::new(),
    }
}

/// One page in the shape of AO3's HTML download, so the reader splits it into chapters.
fn wattpad_html(story: &serde_json::Value, zip: &[u8]) -> Result<String> {
    let esc = |v: &serde_json::Value| v.as_str().unwrap_or("").replace('&', "&amp;").replace('<', "&lt;");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip)).context("Wattpad sent a broken download")?;
    let mut html = format!(
        "<html><head><meta charset=\"utf-8\"></head><body><div id=\"preface\"><h1>{}</h1><a rel=\"author\">{}</a></div><div id=\"chapters\">",
        esc(&story["title"]),
        esc(&story["user"]["name"])
    );
    let parts = story["parts"].as_array().into_iter().flatten().filter(|p| p["draft"] != true);
    for (i, part) in parts.enumerate() {
        let title = esc(&part["title"]);
        // The reader starts a chapter at headings that begin with "Chapter".
        let title = if title.to_lowercase().starts_with("chapter") { title } else { format!("Chapter {}: {title}", i + 1) };
        html += &format!("<h2>{title}</h2>");
        zip.by_name(&part["id"].to_string())
            .map_err(|_| anyhow!("Wattpad did not include \"{title}\" in the download. It may be a paid chapter."))?
            .take(MAX_BOOK_BYTES)
            .read_to_string(&mut html)?;
    }
    Ok(html + "</div></body></html>")
}

/// The ratings a search can ask for, mildest first.
pub const RATINGS: [&str; 4] = ["General", "Teen", "Mature", "Explicit"];

/// What to search for. Empty fields are left out.
#[derive(Debug, Clone, Default)]
pub struct Search {
    /// Free text: titles, summaries, authors, tags.
    pub words: String,
    pub fandom: String,
    /// Ships, comma-separated, e.g. "Hatake Kakashi/Umino Iruka".
    pub relationship: String,
    /// Comma-separated.
    pub characters: String,
    /// Comma-separated tags of any kind.
    pub tags: String,
    /// One of `RATINGS`; empty = any.
    pub rating: String,
    pub complete_only: bool,
    /// AO3 sort column: "_score", "kudos_count", "revised_at", "word_count".
    pub sort: String,
}

impl Search {
    pub fn is_empty(&self) -> bool {
        self.text().is_empty()
    }

    /// Every field in one line, for sites with a single search box. AO3 tag names are cut to
    /// their plain part: Wattpad finds 201,635 for "Harry Potter", 60,771 for "Harry Potter - J. K. Rowling".
    fn text(&self) -> String {
        let tags = [&self.fandom, &self.relationship, &self.characters, &self.tags].into_iter().flat_map(|f| f.split(',')).map(plain_tag);
        std::iter::once(self.words.clone())
            .chain(tags)
            .flat_map(|f| f.split(['/', '&']).flat_map(str::split_whitespace).map(String::from).collect::<Vec<_>>())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// An AO3 tag name without what only tells tags apart: "Harry Potter - J. K. Rowling",
/// "Naruto (Anime & Manga)" and "僕のヒーローアカデミア | My Hero Academia" lose the author, the
/// parentheses and all but the last name. Each person in a ship is cut on their own.
fn plain_tag(name: &str) -> String {
    let mut bare = String::new();
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => bare.push(c),
            _ => {}
        }
    }
    bare.split(['/', '&'])
        .map(|part| part.rsplit(" | ").next().unwrap_or(part))
        .map(|part| part.split(" - ").next().unwrap_or(part))
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The kinds of AO3 tag a search can pick from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    Fandom,
    Relationship,
    Character,
    Freeform,
}

/// AO3's own tag names for `term`, best first. Only these find every work: AO3 matches tag names
/// exactly, so a typed "Harry Potter x Draco Malfoy" found 5 works where the tag
/// "Draco Malfoy/Harry Potter" has 78,244. With `fandoms` (comma-separated), relationships and
/// characters come from those fandoms only. Answers are kept on disk (see `known_tags`).
pub fn suggest_tags(kind: TagKind, term: &str, fandoms: &str) -> Result<Vec<String>> {
    let term = term.trim();
    if term.chars().count() < 2 {
        return Ok(vec![]);
    }
    let url = suggest_url(kind, fandoms) + &encode(term);
    if let Some((_, names, _)) = known().iter().find(|(u, ..)| *u == url) {
        return Ok(names.clone());
    }
    // One try, no retries: AO3 can take 10-50 s when busy, and more requests only slow it further.
    let mut resp = agent()
        .get(&url)
        .config()
        .timeout_global(Some(Duration::from_secs(45)))
        .build()
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Timeout(_) => anyhow!("AO3 is taking too long, it may be busy."),
            e => anyhow!("Couldn't reach AO3 ({e})."),
        })?;
    if resp.status() != 200 {
        bail!("AO3 is busy (HTTP {}).", resp.status().as_u16());
    }
    let names = parse_suggestions(&resp.body_mut().read_to_string()?)?;
    let mut known = known();
    if known.len() >= 2000 {
        known.remove(0);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    known.push((url, names.clone(), now));
    let _ = std::fs::write(known_file(), serde_json::to_vec(&*known).unwrap_or_default());
    Ok(names)
}

/// Instant suggestions from earlier answers, while `suggest_tags` asks AO3: names of the same
/// kind (and fandoms) that contain every word of `term`.
pub fn known_tags(kind: TagKind, term: &str, fandoms: &str) -> Vec<String> {
    let term = term.trim();
    if term.chars().count() < 2 {
        return vec![];
    }
    let url = suggest_url(kind, fandoms);
    match_known(&known(), &url, term)
}

fn match_known(known: &[(String, Vec<String>, u64)], prefix: &str, term: &str) -> Vec<String> {
    let words: Vec<String> = term.to_lowercase().split_whitespace().map(String::from).collect();
    let mut out: Vec<String> = vec![];
    for name in known.iter().filter(|(u, ..)| u.starts_with(prefix)).flat_map(|(_, names, _)| names) {
        let lower = name.to_lowercase();
        if words.iter().all(|w| lower.contains(w.as_str())) && !out.contains(name) {
            out.push(name.clone());
        }
    }
    // Shortest first: "Naruto" before "Naruto: Shippuden" when both match.
    out.sort_by_key(|n| n.len());
    out.truncate(15);
    out
}

/// The autocomplete address up to the term, which is appended encoded.
fn suggest_url(kind: TagKind, fandoms: &str) -> String {
    let in_fandom = |what: &str| format!("{what}_in_fandom?fandom={}&term=", encode(fandoms));
    let path = match kind {
        TagKind::Fandom => "fandom?term=".into(),
        TagKind::Freeform => "freeform?term=".into(),
        _ if fandoms.trim().is_empty() => format!("{}?term=", if kind == TagKind::Relationship { "relationship" } else { "character" }),
        TagKind::Relationship => in_fandom("relationship"),
        TagKind::Character => in_fandom("character"),
    };
    format!("{}/autocomplete/{path}", AO3.home)
}

/// AO3's answers by address, with when they came (seconds); older than 30 days are asked again.
fn known() -> std::sync::MutexGuard<'static, Vec<(String, Vec<String>, u64)>> {
    static KNOWN: std::sync::OnceLock<Mutex<Vec<(String, Vec<String>, u64)>>> = std::sync::OnceLock::new();
    KNOWN
        .get_or_init(|| {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let mut saved: Vec<(String, Vec<String>, u64)> = std::fs::read(known_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            saved.retain(|(.., at)| now.saturating_sub(*at) < 30 * 24 * 3600);
            Mutex::new(saved)
        })
        .lock()
        .unwrap()
}

fn known_file() -> std::path::PathBuf {
    crate::paths::data_dir().join("tag_suggestions.json")
}

fn parse_suggestions(json: &str) -> Result<Vec<String>> {
    let json: serde_json::Value = serde_json::from_str(json).context("AO3 sent something that is not a tag list")?;
    Ok(json.as_array().into_iter().flatten().filter_map(|t| Some(t["name"].as_str()?.to_string())).collect())
}

/// Where a search can look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchSite {
    Ao3,
    SquidgeWorld,
    Wattpad,
    FanFiction,
}

impl SearchSite {
    pub const ALL: [Self; 4] = [Self::Ao3, Self::SquidgeWorld, Self::Wattpad, Self::FanFiction];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ao3 => AO3.name,
            Self::SquidgeWorld => SQUIDGE.name,
            Self::Wattpad => "Wattpad",
            Self::FanFiction => "FanFiction.net",
        }
    }

    /// What to expect from this site, in one sentence.
    pub fn note(self) -> &'static str {
        match self {
            Self::Ao3 => "The largest archive. It can be slow when busy: if so, open the search in your browser.",
            Self::SquidgeWorld => "A smaller archive with the same filters as AO3.",
            Self::Wattpad => "Wattpad searches all your words at once and only sorts by best match.",
            Self::FanFiction => "FanFiction.net only allows searching in a browser. Open it there, then add the story's link to Fander.",
        }
    }

    /// False when the site refuses apps: offer `url` in the browser instead of `search`.
    pub fn in_app(self) -> bool {
        self != Self::FanFiction
    }

    /// The same search on the site itself, for the browser.
    pub fn url(self, q: &Search) -> String {
        match self {
            Self::Ao3 => otw_search_url(&AO3, q, 1),
            Self::SquidgeWorld => otw_search_url(&SQUIDGE, q, 1),
            Self::Wattpad => format!("https://www.wattpad.com/search/{}", encode(&q.text())),
            Self::FanFiction => format!("https://www.fanfiction.net/search/?type=story&ready=1&keywords={}", encode(&q.text())),
        }
    }
}

/// One page of search results.
#[derive(Debug, Clone, Default)]
pub struct SearchPage {
    /// Add them with `fetch_info` on `url`.
    pub works: Vec<StoryInfo>,
    pub total: u64,
    pub has_more: bool,
}

/// Searches one site, 20 to 25 works per page (`page` is 1-based). Usually about a second each; AO3 can take much longer when busy.
pub fn search(site: SearchSite, q: &Search, page_no: u32, ao3_cookie: Option<&str>) -> Result<SearchPage> {
    let otw = |otw: &Otw| Ok(parse_otw_search(otw, &page(&otw_search_url(otw, q, page_no), ao3_cookie, "works-search region")?));
    match site {
        SearchSite::Ao3 => otw(&AO3),
        SearchSite::SquidgeWorld => otw(&SQUIDGE),
        SearchSite::Wattpad => parse_wattpad_search(&page(&wattpad_search_url(q, page_no), None, "\"stories\"")?, &q.rating),
        SearchSite::FanFiction => bail!("{}", site.note()),
    }
}

fn encode(v: &str) -> String {
    v.trim()
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn otw_search_url(site: &Otw, q: &Search, page: u32) -> String {
    let mut url = format!("{}/works/search?view_adult=true&page={}", site.home, page.max(1));
    let rating = RATINGS.iter().position(|r| *r == q.rating).map_or("", |i| site.ratings[i]);
    let sort = if q.sort.is_empty() { "_score" } else { &q.sort };
    for (key, val) in [
        ("query", q.words.as_str()),
        ("fandom_names", &q.fandom),
        ("relationship_names", &q.relationship),
        ("character_names", &q.characters),
        ("other_tag_names", &q.tags),
        ("rating_ids", rating),
        ("complete", if q.complete_only { "T" } else { "" }),
        ("sort_column", sort),
    ] {
        if !val.trim().is_empty() {
            url += &format!("&work_search%5B{key}%5D={}", encode(val));
        }
    }
    url
}

fn parse_otw_search(site: &Otw, page: &str) -> SearchPage {
    use scraper::{ElementRef, Html, Selector};
    let doc = Html::parse_document(page);
    let sel = |s: &str| Selector::parse(s).unwrap();
    let clean = |e: ElementRef| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let works = doc
        .select(&sel("li.work.blurb"))
        .filter_map(|w| {
            let one = |s: &str| w.select(&sel(s)).next().map(clean).unwrap_or_default();
            let all = |s: &str| w.select(&sel(s)).map(clean).collect::<Vec<_>>();
            let link = w.select(&sel("h4.heading a[href^='/works/']")).next()?;
            let id = link.value().attr("href")?.trim_start_matches("/works/").split(|c: char| !c.is_ascii_digit()).next()?.to_string();
            let chapters = one("dd.chapters");
            let mut tags = all("li.relationships a.tag");
            tags.extend(all("li.characters a.tag"));
            tags.extend(all("li.freeforms a.tag"));
            Some(StoryInfo {
                url: format!("{}/works/{id}", site.home),
                site: site.name.into(),
                title: clean(link),
                author: all("h4.heading a[rel=author]").join(", "),
                summary: w
                    .select(&sel("blockquote.summary p"))
                    .map(clean)
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n\n"),
                fandoms: all("h5.fandoms a.tag"),
                tags,
                rating: w.select(&sel("span.rating")).next().and_then(|e| e.value().attr("title")).unwrap_or("").into(),
                words: one("dd.words").replace([',', ' '], "").parse().unwrap_or(0),
                status: status_of(&chapters).into(),
                chapters,
                download_url: String::new(),
            })
        })
        .collect();
    let total = doc
        .select(&sel("h3.heading"))
        .map(clean)
        .find(|h| h.contains("Found"))
        .and_then(|h| h.split_whitespace().next()?.replace(',', "").parse().ok())
        .unwrap_or(0);
    SearchPage { works, total, has_more: doc.select(&sel("a[rel=next]")).next().is_some() }
}

fn wattpad_search_url(q: &Search, page: u32) -> String {
    format!(
        "https://www.wattpad.com/v4/search/stories?query={}&mature=1{}&limit=20&offset={}&fields=stories({WATTPAD_FIELDS}),total,nextUrl",
        encode(&q.text()),
        if q.complete_only { "&filter=complete" } else { "" },
        (page.max(1) - 1) * 20
    )
}

/// Wattpad only marks stories mature or not, so `rating` keeps one side or the other.
fn parse_wattpad_search(json: &str, rating: &str) -> Result<SearchPage> {
    let json: serde_json::Value = serde_json::from_str(json)?;
    let mature = RATINGS.iter().position(|r| *r == rating).map(|i| i >= 2);
    let works = json["stories"]
        .as_array()
        .into_iter()
        .flatten()
        // Paid stories can't be downloaded whole.
        .filter(|s| s["isPaywalled"] != true && mature.is_none_or(|m| (s["mature"] == true) == m))
        .map(wattpad_info)
        .collect();
    Ok(SearchPage { works, total: json["total"].as_u64().unwrap_or(0), has_more: json["nextUrl"].is_string() })
}

fn parse_fichub(json: &serde_json::Value) -> Result<StoryInfo> {
    if json["err"].as_i64().unwrap_or(1) != 0 {
        bail!("FicHub: {}", json["msg"].as_str().or(json["info"].as_str()).unwrap_or("story not found"));
    }
    let m = &json["meta"];
    let x = &m["rawExtendedMeta"];
    let s = |v: &serde_json::Value| v.as_str().unwrap_or("").trim().to_string();
    let split = |v: &serde_json::Value| -> Vec<String> {
        s(v).split(['/', ',']).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
    };
    let path = json["epub_url"].as_str().ok_or_else(|| anyhow!("FicHub gave no EPUB link"))?;
    let source = s(&m["source"]);
    let site = source.split('/').nth(2).unwrap_or("").trim_start_matches("www.").to_string();
    let mut tags = split(&x["characters"]);
    tags.extend(split(&x["genres"]));
    let status = match s(&m["status"]).to_lowercase().as_str() {
        "complete" => "Complete",
        "" => "",
        _ => "In progress",
    };
    Ok(StoryInfo {
        url: String::new(),
        site: if site.is_empty() { "FicHub".into() } else { site },
        title: s(&m["title"]),
        author: s(&m["author"]),
        summary: crate::book::parse_html(&s(&m["description"])).into_iter().map(|b| b.text).collect::<Vec<_>>().join("\n\n"),
        fandoms: x["raw_fandom"].as_str().map(|f| vec![f.trim().to_string()]).unwrap_or_default(),
        tags,
        rating: s(&x["rated"]),
        words: m["words"].as_u64().unwrap_or(0),
        chapters: m["chapters"].as_u64().map(|c| c.to_string()).unwrap_or_default(),
        status: status.into(),
        download_url: format!("https://fichub.net{path}"),
    })
}

/// GET a page that must contain `marker` (anything else is an error or login page). Pages are
/// kept for 10 minutes, so repeating a search or saving a story just looked up is instant.
/// The cookie only ever goes to AO3.
fn page(url: &str, ao3_cookie: Option<&str>, marker: &str) -> Result<String> {
    static RECENT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(Vec::new());
    let cookie = ao3_cookie.filter(|_| url.starts_with(AO3.home) || url.starts_with(AO3.downloads));
    let key = format!("{} {url}", cookie.unwrap_or(""));
    {
        let mut recent = RECENT.lock().unwrap();
        recent.retain(|(_, at, _)| at.elapsed() < Duration::from_secs(600));
        if let Some((.., body)) = recent.iter().find(|(k, ..)| *k == key) {
            return Ok(body.clone());
        }
    }
    let body = String::from_utf8_lossy(&get(&agent(), url, cookie)?).into_owned();
    if !body.contains(marker) {
        bail!("The site answered with an unexpected page.");
    }
    let mut recent = RECENT.lock().unwrap();
    if recent.len() >= 24 {
        recent.remove(0);
    }
    recent.push((key, Instant::now(), body.clone()));
    Ok(body)
}

/// GET. Retries dropped connections, rate limits and gateway errors
/// (AO3 is slow and bursty: 502/504/525 and resets are common and usually pass on a retry).
fn get(agent: &Agent, url: &str, cookie: Option<&str>) -> Result<Vec<u8>> {
    const TRIES: u32 = 4;
    let mut wait = 3;
    for attempt in 1.. {
        let mut req = agent
            .get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "text/html,application/xhtml+xml,application/epub+zip,*/*;q=0.8")
            .header("Accept-Language", "en-US,en;q=0.7");
        if let Some(c) = cookie.filter(|c| !c.is_empty()) {
            req = req.header("Cookie", c);
        }
        let mut resp = match req.call() {
            Ok(r) => r,
            Err(e) if attempt < TRIES && retryable(&e) => {
                std::thread::sleep(Duration::from_secs(wait));
                wait *= 2;
                continue;
            }
            Err(e) => return Err(e).with_context(|| format!("GET {url}")),
        };
        let status = resp.status().as_u16();
        if matches!(status, 429 | 500 | 502 | 503 | 504 | 520..=527) && attempt < TRIES {
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
                .unwrap_or(wait)
                .min(60);
            std::thread::sleep(Duration::from_secs(retry_after));
            wait *= 2;
            continue;
        }
        if status == 429 {
            bail!("The site is too busy to answer apps right now (HTTP 429). Wait a minute and try again.");
        }
        if !(200..300).contains(&status) {
            bail!("HTTP {status} from {url}");
        }
        match resp.body_mut().with_config().limit(MAX_BOOK_BYTES).read_to_vec() {
            Ok(bytes) => return Ok(bytes),
            // Body cut off mid-download: start over.
            Err(e) if attempt < TRIES && retryable(&e) => {
                std::thread::sleep(Duration::from_secs(wait));
                wait *= 2;
            }
            Err(e) => return Err(e).with_context(|| format!("reading {url}")),
        }
    }
    unreachable!()
}

/// Network hiccups worth another try; not bad URLs or oversized bodies.
fn retryable(e: &ureq::Error) -> bool {
    matches!(e, ureq::Error::Io(_) | ureq::Error::Timeout(_) | ureq::Error::ConnectionFailed | ureq::Error::HostNotFound)
}

fn ensure_zip(bytes: &[u8]) -> Result<()> {
    if !bytes.starts_with(b"PK") {
        bail!("Download is not an EPUB (site returned an error page?)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_sites() {
        assert_eq!(detect("https://archiveofourown.org/works/123/chapters/456").unwrap(), Site::Otw(&AO3, 123));
        assert_eq!(detect(" https://archiveofourown.org/works/9?x=1 ").unwrap(), Site::Otw(&AO3, 9));
        assert_eq!(detect("https://squidgeworld.org/works/90117").unwrap(), Site::Otw(&SQUIDGE, 90117));
        assert_eq!(detect("https://www.wattpad.com/story/81573543-text-me").unwrap(), Site::Wattpad(81573543));
        assert_eq!(detect("https://www.fanfiction.net/s/5782108/1/").unwrap(), Site::FicHub);
        assert!(detect("archiveofourown.org/works/1").is_err());
        assert!(detect("https://archiveofourown.org/tags/x").is_err());
        assert!(detect("https://www.wattpad.com/298298427-text-me-intro").is_err());
    }

    #[test]
    fn parses_otw_story_download() {
        let page = r#"<html><body><div id="preface"><h2 class="toc-heading">Preface</h2>
            <p class="message"><b>My Fic</b></p><div class="meta"><dl class="tags">
              <dt>Rating:</dt><dd><a>Teen And Up Audiences</a></dd>
              <dt>Archive Warning:</dt><dd><a>No Archive Warnings Apply</a></dd>
              <dt>Fandoms:</dt><dd><a>Naruto</a>, <a>Boruto</a></dd>
              <dt>Relationship:</dt><dd><a>Hatake Kakashi/Umino Iruka</a></dd>
              <dt>Characters:</dt><dd><a>Hatake Kakashi</a></dd>
              <dt>Additional Tags:</dt><dd><a>Fluff</a>, <a>Slow Burn</a></dd>
              <dt>Stats:</dt><dd> Published: 2019-03-17
                Words: 12,345
                Chapters: 3/? </dd></dl>
            <h1>My Fic</h1><div class="byline">by <a rel="author" href="/users/a">Author A</a></div>
            <p>Summary</p><blockquote class="userstuff"><p>First line.</p><p>Second line.</p></blockquote>
            <p>Notes</p><blockquote class="userstuff"><p>Thanks!</p></blockquote></div></div>
            <div id="chapters"><h2>Chapter 1</h2><p>Hi.</p></div></body></html>"#;
        let i = parse_otw_story(page);
        assert_eq!((i.title.as_str(), i.author.as_str()), ("My Fic", "Author A"));
        assert_eq!(i.rating, "Teen And Up Audiences");
        assert_eq!(i.fandoms, ["Naruto", "Boruto"]);
        assert_eq!(i.tags, ["Hatake Kakashi/Umino Iruka", "Hatake Kakashi", "Fluff", "Slow Burn"]);
        assert_eq!((i.words, i.chapters.as_str(), i.status.as_str()), (12345, "3/?", "In progress"));
        assert_eq!(i.summary, "First line.\n\nSecond line.");
        assert_eq!(i.format(), "html");
        // Without a summary, the author's notes are not one.
        let no_summary = page.replace("<p>Summary</p><blockquote class=\"userstuff\"><p>First line.</p><p>Second line.</p></blockquote>", "");
        assert_eq!(parse_otw_story(&no_summary).summary, "");
    }

    #[test]
    fn reads_wattpad_stories() {
        let story = |extra: &str| format!(r#"{{"id":"7","title":"Ninja & Co","user":{{"name":"ann"}},"description":"Hi.\n \n\nVote!","completed":true,"numParts":2,"length":600,"tags":["naruto"]{extra}}}"#);
        let json = format!(r#"{{"total":3,"nextUrl":"x","stories":[{},{},{}]}}"#, story(r#","mature":false"#), story(r#","mature":true"#), story(r#","isPaywalled":true"#));
        assert_eq!(parse_wattpad_search(&json, "").unwrap().works.len(), 2);
        assert_eq!(parse_wattpad_search(&json, "Teen").unwrap().works[0].rating, "");
        let r = parse_wattpad_search(&json, "Explicit").unwrap();
        assert_eq!((r.total, r.has_more, r.works.len()), (3, true, 1));
        let w = &r.works[0];
        assert_eq!(w.summary, "Hi.\n\nVote!");
        assert_eq!((w.url.as_str(), w.rating.as_str(), w.status.as_str()), ("https://www.wattpad.com/story/7", "Mature", "Complete"));

        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        for (name, text) in [("11", "<p>One.</p>"), ("12", "<p>Two.</p>")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut zip, text.as_bytes()).unwrap();
        }
        let zip = zip.finish().unwrap().into_inner();
        let full: serde_json::Value = serde_json::from_str(&story(r#","parts":[{"id":11,"title":"intro"},{"id":12,"title":"Chapter 2"},{"id":13,"title":"x","draft":true}]"#)).unwrap();
        let doc = crate::book::parse_html_document(&wattpad_html(&full, &zip).unwrap(), "");
        assert_eq!((doc.title.as_str(), doc.author.as_str()), ("Ninja & Co", "ann"));
        assert_eq!(doc.chapters.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Chapter 1: intro", "Chapter 2"]);
        assert_eq!(doc.chapters[1].blocks.last().unwrap().text, "Two.");
        // A chapter missing from the download is an error, not a silently shorter book.
        let paid = serde_json::json!({"title":"t","parts":[{"id":99,"title":"x"}]});
        assert!(wattpad_html(&paid, &zip).is_err());
    }

    /// Every searchable site, live: `cargo test -p fander-core live_search -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_search() {
        let q = Search { fandom: "Naruto".into(), characters: "Hatake Kakashi".into(), rating: "Teen".into(), ..Default::default() };
        for site in SearchSite::ALL.into_iter().filter(|s| s.in_app()) {
            let t = Instant::now();
            let r = search(site, &q, 1, None);
            println!("{}: {:?} in {:?}", site.name(), r.as_ref().map(|r| (r.total, r.works.len())), t.elapsed());
            // AO3 may be too busy for apps; the others must answer.
            let Ok(r) = r else { assert_eq!(site, SearchSite::Ao3); continue };
            let w = &r.works[0];
            let t = Instant::now();
            let info = fetch_info(&w.url, None).unwrap();
            let looked_up = t.elapsed();
            let bytes = download(&info, None).unwrap();
            let doc = crate::book::parse_html_document(&String::from_utf8_lossy(&bytes), "");
            println!("  {} by {}: looked up in {looked_up:?}, saved in {:?}, {} chapters, {} words (site says {}, {})", info.title, info.author, t.elapsed(), doc.chapters.len(), doc.word_count(), info.chapters, info.words);
            assert_eq!((&w.title, &w.url), (&info.title, &info.url));
        }
    }

    #[test]
    fn parses_fichub_response() {
        let json: serde_json::Value = serde_json::from_str(r#"{"err":0,"epub_url":"/cache/epub/x.epub",
            "meta":{"title":"HPMOR","author":"Less Wrong","chapters":122,"words":661619,"status":"complete",
            "description":"<p>Petunia married a biochemist.</p>","source":"https://www.fanfiction.net/s/5782108/1/",
            "rawExtendedMeta":{"characters":"Harry P., Hermione G.","genres":"Drama/Humor","rated":"T","raw_fandom":"Harry Potter"}}}"#).unwrap();
        let i = parse_fichub(&json).unwrap();
        assert_eq!((i.title.as_str(), i.words, i.chapters.as_str(), i.status.as_str()), ("HPMOR", 661619, "122", "Complete"));
        assert_eq!(i.site, "fanfiction.net");
        assert_eq!(i.tags, ["Harry P.", "Hermione G.", "Drama", "Humor"]);
        assert_eq!(i.fandoms, ["Harry Potter"]);
        assert_eq!(i.summary, "Petunia married a biochemist.");
        assert_eq!(i.download_url, "https://fichub.net/cache/epub/x.epub");
        assert_eq!(i.format(), "epub");
        assert!(parse_fichub(&serde_json::json!({"err":1,"msg":"nope"})).is_err());
    }

    #[test]
    fn tags_for_single_box_sites() {
        assert_eq!(plain_tag("Harry Potter - J. K. Rowling"), "Harry Potter");
        assert_eq!(plain_tag("Naruto (Anime & Manga)"), "Naruto");
        assert_eq!(plain_tag("僕のヒーローアカデミア | Boku no Hero Academia | My Hero Academia"), "My Hero Academia");
        assert_eq!(plain_tag("Draco Malfoy/Original Female Character(s)"), "Draco Malfoy Original Female Character");
        assert_eq!(plain_tag("Hatake Kakashi/Maito Gai | Might Guy"), "Hatake Kakashi Might Guy");
        assert_eq!(plain_tag("Dai-nana-han | Team 7 & Hatake Kakashi"), "Team 7 Hatake Kakashi");
        assert_eq!(plain_tag("Spider-Man - All Media Types"), "Spider-Man");
        let q = Search { words: "time - travel".into(), fandom: "Harry Potter - J. K. Rowling".into(), relationship: "Draco Malfoy/Harry Potter, Hermione Granger & Ron Weasley".into(), ..Default::default() };
        // The user's own words stay as typed.
        assert_eq!(q.text(), "time - travel Harry Potter Draco Malfoy Harry Potter Hermione Granger Ron Weasley");
        let json = r#"[{"id":"Draco Malfoy/Harry Potter","name":"Draco Malfoy/Harry Potter"},{"id":"x","name":"Draco Malfoy & Harry Potter"}]"#;
        assert_eq!(parse_suggestions(json).unwrap(), ["Draco Malfoy/Harry Potter", "Draco Malfoy & Harry Potter"]);
        assert!(parse_suggestions("<html>busy</html>").is_err());
        assert!(suggest_tags(TagKind::Fandom, " h ", "").unwrap().is_empty());
        assert!(suggest_url(TagKind::Relationship, "").ends_with("/autocomplete/relationship?term="));
        assert!(suggest_url(TagKind::Character, "Naruto, Boruto").ends_with("/autocomplete/character_in_fandom?fandom=Naruto%2C%20Boruto&term="));
        assert!(suggest_url(TagKind::Fandom, "Naruto").ends_with("/autocomplete/fandom?term="));
        let prefix = suggest_url(TagKind::Fandom, "");
        let known = vec![
            (prefix.clone() + "nar", vec!["Naruto: Shippuden".to_string(), "Naruto".to_string(), "Boruto".to_string()], 0),
            (prefix.clone() + "naruto%20s", vec!["Naruto: Shippuden".to_string()], 0),
            (suggest_url(TagKind::Character, "") + "nar", vec!["Uzumaki Naruto".to_string()], 0),
        ];
        assert_eq!(match_known(&known, &prefix, "NARUTO"), ["Naruto", "Naruto: Shippuden"]);
        assert_eq!(match_known(&known, &prefix, "shipp naru"), ["Naruto: Shippuden"]);
    }

    /// AO3's suggestions, live, and that searching a picked one finds what the tag holds:
    /// `cargo test -p fander-core live_tags -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_tags() {
        let t = Instant::now();
        let fandom = suggest_tags(TagKind::Fandom, "harry potter", "").unwrap();
        println!("fandoms in {:?}: {:?}", t.elapsed(), &fandom[..fandom.len().min(3)]);
        assert!(fandom.iter().any(|f| f == "Harry Potter - J. K. Rowling"));
        let t = Instant::now();
        let ships = suggest_tags(TagKind::Relationship, "draco", "Harry Potter - J. K. Rowling").unwrap();
        println!("ships in fandom in {:?}: {:?}", t.elapsed(), &ships[..ships.len().min(3)]);
        assert!(ships.iter().any(|s| s == "Draco Malfoy/Harry Potter"));
        let t = Instant::now();
        assert_eq!(suggest_tags(TagKind::Relationship, "draco", "Harry Potter - J. K. Rowling").unwrap(), ships);
        assert!(t.elapsed() < Duration::from_millis(5), "second ask comes from memory");
        let chars = suggest_tags(TagKind::Character, "hermione", "Harry Potter - J. K. Rowling, Harry Potter (Movies)").unwrap();
        println!("characters in two fandoms: {:?}", &chars[..chars.len().min(3)]);
        assert!(chars.iter().any(|c| c == "Hermione Granger"));
        let picked = Search { relationship: "Draco Malfoy/Harry Potter".into(), ..Default::default() };
        let typed = Search { relationship: "Harry Potter x Draco Malfoy".into(), ..Default::default() };
        let (picked, typed) = (search(SearchSite::Ao3, &picked, 1, None).unwrap().total, search(SearchSite::Ao3, &typed, 1, None).unwrap().total);
        println!("AO3: picked tag finds {picked}, typed ship finds {typed}");
        assert!(picked > 50_000 && typed < 100);
    }

    #[test]
    fn builds_and_parses_otw_search() {
        let q = Search {
            words: "kakashi sensei".into(),
            relationship: "Hatake Kakashi/Umino Iruka".into(),
            tags: "Fluff, Slow Burn".into(),
            rating: "Teen".into(),
            complete_only: true,
            ..Default::default()
        };
        let url = otw_search_url(&AO3, &q, 2);
        assert!(url.contains("page=2"));
        assert!(url.contains("work_search%5Bquery%5D=kakashi%20sensei"));
        assert!(url.contains("work_search%5Brelationship_names%5D=Hatake%20Kakashi%2FUmino%20Iruka"));
        assert!(url.contains("work_search%5Brating_ids%5D=11"));
        assert!(otw_search_url(&SQUIDGE, &q, 1).contains("work_search%5Brating_ids%5D=1063754177"));
        assert!(SearchSite::FanFiction.url(&q).ends_with("keywords=kakashi%20sensei%20Hatake%20Kakashi%20Umino%20Iruka%20Fluff%20Slow%20Burn"));
        assert!(url.contains("work_search%5Bother_tag_names%5D=Fluff%2C%20Slow%20Burn"));
        assert!(url.contains("work_search%5Bcomplete%5D=T"));
        assert!(url.contains("work_search%5Bsort_column%5D=_score"));
        assert!(!url.contains("fandom_names"));

        let page = r#"<html><body><h3 class="heading">52,232 Found</h3><ol class="work index group">
          <li id="work_8211566" class="work blurb group work-8211566" role="article">
            <div class="header module"><h4 class="heading">
              <a href="/works/8211566">Of Harrowed Hearts</a> by <a rel="author" href="/users/S">Sable_Scribe</a></h4>
              <h5 class="fandoms heading"><a class="tag" href="/tags/Naruto/works">Naruto</a></h5>
              <ul class="required-tags"><li><a><span class="rating-teen rating" title="Teen And Up Audiences"></span></a></li></ul></div>
            <ul class="tags commas"><li class='warnings'><a class="tag">No Archive Warnings Apply</a></li>
              <li class='relationships'><a class="tag">Uchiha Sasuke/Uzumaki Naruto</a></li>
              <li class='characters'><a class="tag">Hatake Kakashi</a></li><li class='freeforms'><a class="tag">Fix-It</a></li></ul>
            <blockquote class="userstuff summary"><p>One.</p><p>&nbsp;</p><p>Two.</p></blockquote>
            <dl class="stats"><dd class="words">247,273</dd><dd class="chapters"><a href="/c">37</a>/?</dd></dl>
          </li></ol><a rel="next" href="/works/search?page=2">Next</a></body></html>"#;
        let r = parse_otw_search(&AO3, page);
        assert_eq!((r.total, r.has_more, r.works.len()), (52232, true, 1));
        let w = &r.works[0];
        assert_eq!(w.url, "https://archiveofourown.org/works/8211566");
        assert_eq!((w.title.as_str(), w.author.as_str()), ("Of Harrowed Hearts", "Sable_Scribe"));
        assert_eq!(w.fandoms, ["Naruto"]);
        assert_eq!(w.tags, ["Uchiha Sasuke/Uzumaki Naruto", "Hatake Kakashi", "Fix-It"]);
        assert_eq!((w.rating.as_str(), w.words, w.chapters.as_str(), w.status.as_str()), ("Teen And Up Audiences", 247273, "37/?", "In progress"));
        assert_eq!(w.summary, "One.\n\nTwo.");
        assert!(!parse_otw_search(&AO3, "<html></html>").has_more);
    }
}
