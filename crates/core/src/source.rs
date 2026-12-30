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
    /// Search ids of `AO3_RATINGS`; empty where the site has none.
    ratings: [&'static str; 5],
}

const AO3: Otw = Otw {
    name: "Archive of Our Own",
    home: "https://archiveofourown.org",
    downloads: "https://download.archiveofourown.org",
    ratings: ["9", "10", "11", "12", "13"],
};
const SQUIDGE: Otw = Otw {
    name: "SquidgeWorld",
    home: "https://squidgeworld.org",
    downloads: "https://squidgeworld.org",
    ratings: ["", "1063754178", "1063754177", "1063754176", "1063754175"],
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

/// The story link in what was typed or pasted into the search box, if it is one: a single word
/// with a site and a path, "https://" added when missing. Anything else is a search.
pub fn as_link(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.contains(char::is_whitespace) {
        return None;
    }
    if t.starts_with("http://") || t.starts_with("https://") {
        return Some(t.to_string());
    }
    let (host, _) = t.split_once('/')?;
    host.contains('.').then(|| format!("https://{t}"))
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
    /// Kudos (AO3) or votes (Wattpad); 0 if unknown.
    pub likes: u64,
    /// Hits (AO3) or reads (Wattpad); 0 if unknown.
    pub reads: u64,
    /// Last update, "YYYY-MM-DD" (empty if unknown).
    pub updated: String,
    /// Cover image link (Wattpad); empty when the site has none.
    pub cover: String,
    /// AO3's language name, e.g. "English" or "Español" (empty if unknown).
    pub language: String,
    /// AO3's archive warnings, e.g. "No Archive Warnings Apply".
    pub warnings: Vec<String>,
    /// AO3's categories, e.g. "F/M, M/M" (empty if unknown).
    pub category: String,
    /// AO3 comments and public bookmarks; 0 if none or unknown.
    pub comments: u64,
    pub bookmarks: u64,
    /// What the logged-in user has done with this AO3 work, when the page it came from shows it
    /// (their own lists, others' bookmarks); None when it doesn't say.
    pub marked_for_later: Option<bool>,
    pub bookmarked: Option<bool>,
    pub subscribed: Option<bool>,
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

    /// Popularity and freshness in the site's own words, e.g. "1.2k kudos", "34k hits", "Updated 2024-04-10".
    pub fn facts(&self) -> Vec<String> {
        let (likes, reads) = if self.site == "Wattpad" { ("votes", "reads") } else { ("kudos", "hits") };
        let mut out = vec![];
        if self.likes > 0 {
            out.push(format!("{} {likes}", crate::compact(self.likes as i64)));
        }
        if self.reads > 0 {
            out.push(format!("{} {reads}", crate::compact(self.reads as i64)));
        }
        if !self.updated.is_empty() {
            out.push(format!("Updated {}", self.updated));
        }
        out
    }

    /// Where `sort` (one of `SORTS`) puts this work among other sites' works, highest first; None for
    /// best match. Only for mixing sites: a single site's own order is already right (AO3 sorts all
    /// its results, by columns and in directions a blurb can't reproduce).
    pub fn sort_key(&self, sort: &str) -> Option<u64> {
        match sort {
            "kudos_count" => Some(self.likes),
            "hits" => Some(self.reads),
            "word_count" => Some(self.words),
            "revised_at" => Some(self.updated.replace('-', "").parse().unwrap_or(0)),
            _ => None,
        }
    }
}

/// How results can be ordered: label and AO3 sort column. AO3 sorts all its results; Wattpad
/// only by best match, so the other orders sort what has been loaded.
pub const SORTS: [(&str, &str); 5] = [("Best match", "_score"), ("Popular", "kudos_count"), ("Most read", "hits"), ("Updated", "revised_at"), ("Longest", "word_count")];

/// Every order AO3 sorts by (label and sort column), for searches of AO3 alone.
pub const AO3_SORTS: [(&str, &str); 10] = [
    ("Best match", "_score"),
    ("Creator", "authors_to_sort_on"),
    ("Title", "title_to_sort_on"),
    ("Date posted", "created_at"),
    ("Date updated", "revised_at"),
    ("Word count", "word_count"),
    ("Hits", "hits"),
    ("Kudos", "kudos_count"),
    ("Comments", "comments_count"),
    ("Bookmarks", "bookmarks_count"),
];

/// AO3's sort directions: label and value. Unset, AO3 picks: A to Z for Creator and Title,
/// otherwise highest or newest first.
pub const SORT_DIRECTIONS: [(&str, &str); 2] = [("Descending", "desc"), ("Ascending", "asc")];

/// "12 Dec 2026" (AO3 listings) as "2026-12-12"; anything else stays as it is.
fn iso_date(date: &str) -> String {
    let parts: Vec<&str> = date.split_whitespace().collect();
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    match parts[..] {
        [d, m, y] => match (d.parse::<u32>(), months.iter().position(|x| *x == m)) {
            (Ok(d), Some(m)) => format!("{y}-{:02}-{d:02}", m + 1),
            _ => date.to_string(),
        },
        _ => date.to_string(),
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
    // AO3's CDN keeps a download for minutes after a new chapter is posted. A different
    // `updated_at` each second (as AO3's own links carry) always gets a fresh copy.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    page(&format!("{}/downloads/{id}/fander.html?updated_at={now}", site.downloads), ao3_cookie, "id=\"chapters\"")
        .with_context(|| format!("Couldn't get work {id} from {}. If it is restricted to logged-in users, log in to AO3 in Settings", site.name))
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
            "Archive Warning" => info.warnings = values(),
            "Category" | "Categorie" => info.category = values().join(", "),
            "Language" => info.language = clean(dd),
            "Fandom" => info.fandoms = values(),
            "Relationship" | "Character" | "Additional Tag" => info.tags.extend(values()),
            "Stat" => {
                let stats = clean(dd);
                let after = |label: &str| stats.split_once(label).and_then(|(_, v)| v.split_whitespace().next()).unwrap_or("").to_string();
                info.words = after("Words:").replace(',', "").parse().unwrap_or(0);
                info.likes = after("Kudos:").replace(',', "").parse().unwrap_or(0);
                info.reads = after("Hits:").replace(',', "").parse().unwrap_or(0);
                info.comments = after("Comments:").replace(',', "").parse().unwrap_or(0);
                info.bookmarks = after("Bookmarks:").replace(',', "").parse().unwrap_or(0);
                info.updated = ["Updated:", "Completed:", "Published:"].iter().map(|l| after(l)).find(|d| !d.is_empty()).unwrap_or_default();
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

const WATTPAD_FIELDS: &str = "id,title,user(name),description,completed,numParts,length,tags,mature,isPaywalled,voteCount,readCount,lastPublishedPart(createDate),cover";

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
        likes: s["voteCount"].as_u64().unwrap_or(0),
        reads: s["readCount"].as_u64().unwrap_or(0),
        updated: text(&s["lastPublishedPart"]["createDate"]).chars().take(10).collect(),
        cover: text(&s["cover"]),
        ..Default::default()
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

/// Logs in to AO3 as the user, who typed `login` (name or email) and `password` into the app.
/// Returns their user name and the session cookies to keep (for `fetch_info`, `search`…): logged-in
/// searches also find works AO3 hides from guests. The password goes to AO3 once and is never kept.
pub fn ao3_login(login: &str, password: &str) -> Result<(String, String)> {
    // Its own cookie jar: only what this log-in sets is kept.
    let agent: Agent = Agent::config_builder().http_status_as_error(false).timeout_global(Some(Duration::from_secs(60))).build().into();
    let busy = |status: u16| status == 429 || status >= 500;
    let mut resp = agent.get(&format!("{}/users/login", AO3.home)).header("User-Agent", USER_AGENT).call().context("AO3 unreachable")?;
    if busy(resp.status().as_u16()) {
        bail!("AO3 is busy (HTTP {}). Try again in a minute.", resp.status().as_u16());
    }
    let token = login_token(&resp.body_mut().read_to_string()?).ok_or_else(|| anyhow!("AO3's log-in page has changed; Fander can't log in for now."))?;
    let mut resp = agent
        .post(&format!("{}/users/login", AO3.home))
        .header("User-Agent", USER_AGENT)
        .send_form([("authenticity_token", token.as_str()), ("user[login]", login.trim()), ("user[password]", password), ("user[remember_me]", "1"), ("commit", "Log In")])
        .context("AO3 unreachable")?;
    if busy(resp.status().as_u16()) {
        bail!("AO3 is busy (HTTP {}). Try again in a minute.", resp.status().as_u16());
    }
    let user = logged_in_as(&resp.body_mut().read_to_string()?)?;
    // AO3's own cookies only, not Cloudflare's short-lived ones.
    let cookies = agent.cookie_jar_lock().iter().filter(|c| !c.name().starts_with("__cf") && !c.name().starts_with("_cf")).map(|c| format!("{}={}", c.name(), c.value())).collect::<Vec<_>>().join("; ");
    Ok((user, cookies))
}

fn login_token(page: &str) -> Option<String> {
    let doc = scraper::Html::parse_document(page);
    let sel = scraper::Selector::parse("form#new_user input[name=authenticity_token]").unwrap();
    doc.select(&sel).next()?.value().attr("value").map(String::from)
}

/// The user name AO3 greets on the page after logging in, or why it didn't log in.
fn logged_in_as(page: &str) -> Result<String> {
    let doc = scraper::Html::parse_document(page);
    let sel = |s: &str| scraper::Selector::parse(s).unwrap();
    if let Some(user) = doc.select(&sel("body.logged-in #greeting a[href^='/users/']")).find_map(|a| a.value().attr("href")?.strip_prefix("/users/")?.split('/').next().map(String::from)) {
        return Ok(user);
    }
    let why = doc.select(&sel(".flash.error, #error")).next().map(|e| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "));
    bail!("{}", why.filter(|w| !w.is_empty()).unwrap_or_else(|| "AO3 didn't log you in. Check your user name and password.".into()))
}

/// Leaves kudos on an AO3 work as the logged-in user. False: they were already left.
pub fn ao3_kudos(work_url: &str, ao3_cookie: &str) -> Result<bool> {
    let id = ao3_work_id(work_url)?;
    let s = Ao3Session::new(ao3_cookie)?;
    let (token, page) = s.form_page(&format!("/works/{id}?view_adult=true"))?;
    // Already among the work's kudos: AO3 would only refuse.
    let sel = |s: &str| scraper::Selector::parse(s).unwrap();
    let me = page.select(&sel("#greeting a[href^='/users/']")).find_map(|a| a.value().attr("href")?.strip_prefix("/users/")?.split('/').next().map(String::from));
    if me.is_some_and(|me| page.select(&sel(&format!("#kudos a[href='/users/{me}']"))).next().is_some()) {
        return Ok(false);
    }
    let id = id.to_string();
    // The `.js` answer says what went wrong ("already left kudos") instead of redirecting.
    let (status, body) = s.post("/kudos.js", &token, &[("kudo[commentable_id]", &id), ("kudo[commentable_type]", "Work")])?;
    if status == 201 {
        return Ok(true);
    }
    let why = kudos_errors(&body);
    if why.iter().any(|w| w.contains("already left kudos") || w.contains("taken")) {
        return Ok(false);
    }
    if why.iter().any(|w| w.contains("own work")) {
        bail!("You can't leave kudos on your own story.");
    }
    bail!("{}", if why.is_empty() { "AO3 didn't take the kudos. You may have left kudos on this story already.".into() } else { why.join(" ") })
}

/// Every message in AO3's `{"errors": …}` answer, whatever its shape (field map or list).
fn kudos_errors(body: &str) -> Vec<String> {
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(m) => out.push(m.trim_start_matches('^').to_string()),
            serde_json::Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            serde_json::Value::Object(o) => o.values().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    if let Ok(j) = serde_json::from_str::<serde_json::Value>(body) {
        walk(&j["errors"], &mut out);
    }
    out
}

/// An image from the web (a story cover), for the desktop's image loader.
pub fn fetch_image(url: &str) -> Result<Vec<u8>> {
    if !url.starts_with("https://") {
        bail!("Not an https link: {url}");
    }
    get(&agent(), url, None)
}

/// One comment on an AO3 work, as its comment pages show it (replies left out).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comment {
    pub author: String,
    /// "Chapter 3"; empty for one-chapter works.
    pub chapter: String,
    /// "15 Nov 2018".
    pub date: String,
    /// Plain text, paragraphs separated by blank lines.
    pub text: String,
}

/// One page (1-based, 20 or so) of an AO3 work's comments, newest pages last, and whether more follow.
pub fn ao3_comments(work_url: &str, page_no: u32, ao3_cookie: Option<&str>) -> Result<(Vec<Comment>, bool)> {
    let id = ao3_work_id(work_url)?;
    // shortcut: AO3's own comment-page links use the full-work view, so each page carries the whole story too; the lighter XHR endpoint answers bots with 429.
    let url = format!("{}/works/{id}?view_adult=true&view_full_work=true&show_comments=true&page={}", AO3.home, page_no.max(1));
    let body = String::from_utf8_lossy(&get(&agent(), &url, ao3_cookie)?).into_owned();
    if !body.contains("id=\"main\"") {
        bail!("AO3 answered with an unexpected page.");
    }
    Ok(parse_comments(&body))
}

fn parse_comments(page: &str) -> (Vec<Comment>, bool) {
    use scraper::{ElementRef, Html, Selector};
    let doc = Html::parse_document(page);
    let sel = |s: &str| Selector::parse(s).unwrap();
    let clean = |e: ElementRef| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let comments = doc
        .select(&sel("#comments_placeholder > ol.thread > li.comment"))
        .map(|c| {
            let byline = c.select(&sel("h4.byline")).next();
            // A linked name, a guest's plain name, or bare text ("Account Deleted").
            let author = byline
                .into_iter()
                .flat_map(|b| b.children())
                .find_map(|n| match ElementRef::wrap(n) {
                    Some(e) => (e.value().name() == "a" || (e.value().name() == "span" && e.value().attr("class").is_none())).then(|| clean(e)),
                    None => n.value().as_text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()),
                })
                .unwrap_or_default();
            let date = ["span.date", "abbr.month", "span.year"].iter().filter_map(|s| c.select(&sel(&format!("h4 .posted {s}"))).next().map(clean)).collect::<Vec<_>>().join(" ");
            let text = c
                .select(&sel("blockquote.userstuff"))
                .next()
                .map(|q| crate::book::parse_html(&q.inner_html()).into_iter().map(|b| b.text).collect::<Vec<_>>().join("\n\n"))
                .unwrap_or_default();
            Comment { author, chapter: c.select(&sel("h4 span.parent a")).next().map(clean).unwrap_or_default(), date, text }
        })
        .collect();
    (comments, doc.select(&sel("#comments_placeholder ol.pagination li.next a")).next().is_some())
}

/// Bookmarks an AO3 work on the user's account, with their notes (may be empty).
pub fn ao3_bookmark(work_url: &str, ao3_cookie: &str, notes: &str, private: bool) -> Result<()> {
    let id = ao3_work_id(work_url)?;
    let s = Ao3Session::new(ao3_cookie)?;
    let (token, page) = s.form_page(&format!("/works/{id}?view_adult=true"))?;
    let pseud = pseud_in(&page, "bookmark[pseud_id]").ok_or_else(|| anyhow!("AO3 shows no bookmark form for this work. You may have bookmarked it already."))?;
    let private = if private { "1" } else { "0" };
    let form = [("bookmark[pseud_id]", pseud.as_str()), ("bookmark[bookmarker_notes]", notes.trim()), ("bookmark[tag_string]", ""), ("bookmark[collection_names]", ""), ("bookmark[private]", private), ("bookmark[rec]", "0"), ("commit", "Create")];
    s.expect_redirect(s.post(&format!("/works/{id}/bookmarks"), &token, &form)?)
}

/// Comments on one chapter (0-based, in the order of the download) of an AO3 work.
pub fn ao3_comment(work_url: &str, chapter: usize, ao3_cookie: &str, text: &str) -> Result<()> {
    if text.trim().is_empty() {
        bail!("Write something first.");
    }
    let id = ao3_work_id(work_url)?;
    let s = Ao3Session::new(ao3_cookie)?;
    let (_, index) = s.form_page(&format!("/works/{id}/navigate"))?;
    let chapter_id = chapter_ids(&index).get(chapter).copied().ok_or_else(|| anyhow!("AO3 has no chapter {} for this work any more.", chapter + 1))?;
    let (token, page) = s.form_page(&format!("/works/{id}/chapters/{chapter_id}?view_adult=true"))?;
    let pseud = pseud_in(&page, "comment[pseud_id]").ok_or_else(|| anyhow!("AO3 doesn't let you comment on this work (comments may be off)."))?;
    let form = [("comment[pseud_id]", pseud.as_str()), ("comment[comment_content]", text.trim()), ("commit", "Comment")];
    s.expect_redirect(s.post(&format!("/chapters/{chapter_id}/comments"), &token, &form)?)
}

/// Puts an AO3 work on the user's Marked for Later list (`later`) or takes it off.
/// False: it already was (or wasn't) there, so nothing changed.
pub fn ao3_mark_for_later(work_url: &str, ao3_cookie: &str, later: bool) -> Result<bool> {
    let id = ao3_work_id(work_url)?;
    let s = Ao3Session::new(ao3_cookie)?;
    let (token, page) = s.form_page(&format!("/works/{id}?view_adult=true"))?;
    let marked = work_state(&page).0.ok_or_else(|| anyhow!("AO3 can't mark this story for later. It may be your own, or your history may be turned off in your AO3 preferences."))?;
    if marked == later {
        return Ok(false);
    }
    let action = if later { "mark_for_later" } else { "mark_as_read" };
    s.expect_redirect(s.post(&format!("/works/{id}/{action}"), &token, &[("_method", "patch")])?)?;
    forget_logged_in();
    Ok(true)
}

/// Subscribes the user to an AO3 work, series or author (`url`: a link to it, e.g. a
/// `ListRef::Author` link), or unsubscribes. False: it already was so, nothing changed.
pub fn ao3_subscribe(url: &str, ao3_cookie: &str, subscribe: bool) -> Result<bool> {
    let path = match (detect(url), ListRef::parse(url)) {
        (Ok(Site::Otw(site, id)), _) if site == &AO3 => format!("/works/{id}?view_adult=true"),
        (_, Some(ListRef::Series(id))) => format!("/series/{id}"),
        (_, Some(ListRef::Author(name))) => format!("/users/{}/profile", encode(user_of(&name))),
        _ => bail!("Only AO3 stories, series and authors can be subscribed to."),
    };
    let s = Ao3Session::new(ao3_cookie)?;
    let (token, page) = s.form_page(&path)?;
    let (action, fields, subscribed) = subscription_form(&page).ok_or_else(|| anyhow!("AO3 shows no Subscribe button there."))?;
    if subscribed == subscribe {
        return Ok(false);
    }
    let fields: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    s.expect_redirect(s.post(&action, &token, &fields)?)?;
    forget_logged_in();
    Ok(true)
}

/// On a logged-in work page: whether it is marked for later, bookmarked and subscribed to (None
/// where the page has no such button).
fn work_state(page: &scraper::Html) -> (Option<bool>, Option<bool>, Option<bool>) {
    let sel = |s: &str| scraper::Selector::parse(s).unwrap();
    let marked = page.select(&sel("li.mark form")).find_map(|f| match f.value().attr("action")? {
        a if a.ends_with("/mark_as_read") => Some(true),
        a if a.ends_with("/mark_for_later") => Some(false),
        _ => None,
    });
    let bookmarked = page.select(&sel("li.bookmark a")).next().map(|a| a.text().collect::<String>().contains("Edit"));
    (marked, bookmarked, subscription_form(page).map(|f| f.2))
}

/// The Subscribe (or Unsubscribe) button of a work, series or user page: where it posts, its
/// fields, and whether the user already subscribes.
fn subscription_form(page: &scraper::Html) -> Option<(String, Vec<(String, String)>, bool)> {
    let sel = |s: &str| scraper::Selector::parse(s).unwrap();
    let form = page.select(&sel("form[action*='/subscriptions']")).find(|f| f.select(&sel("input[name='subscription[subscribable_type]']")).next().is_some())?;
    let fields: Vec<(String, String)> = form
        .select(&sel("input[type=hidden]"))
        .filter_map(|i| Some((i.value().attr("name")?.to_string(), i.value().attr("value").unwrap_or("").to_string())))
        .filter(|(name, _)| name != "authenticity_token")
        .collect();
    let subscribed = fields.iter().any(|(name, value)| name == "_method" && value == "delete");
    Some((form.value().attr("action")?.to_string(), fields, subscribed))
}

fn ao3_work_id(url: &str) -> Result<u64> {
    match detect(url)? {
        Site::Otw(site, id) if site == &AO3 => Ok(id),
        _ => bail!("Kudos, bookmarks and comments only work for AO3 stories."),
    }
}

/// AO3's chapter ids in order, from a work's chapter index (`/works/ID/navigate`).
fn chapter_ids(page: &scraper::Html) -> Vec<u64> {
    let sel = scraper::Selector::parse("ol.chapter.index a[href*='/chapters/']").unwrap();
    page.select(&sel).filter_map(|a| a.value().attr("href")?.rsplit('/').next()?.parse().ok()).collect()
}

/// The pseud a form posts as: its only one, or the one AO3 preselects (the default).
fn pseud_in(page: &scraper::Html, field: &str) -> Option<String> {
    let sel = |s: &str| scraper::Selector::parse(s).unwrap();
    let el = page.select(&sel(&format!("[name='{field}']"))).next()?;
    if el.value().name() != "select" {
        return el.value().attr("value").map(String::from);
    }
    el.select(&sel("option[selected]")).next().or_else(|| el.select(&sel("option")).next())?.value().attr("value").map(String::from)
}

/// One action on AO3 as the logged-in user. Its own cookie jar, seeded with the saved log-in, so
/// the session AO3 renews on the first page (with its form token) is the one the post goes with.
struct Ao3Session(Agent);

impl Ao3Session {
    fn new(cookie: &str) -> Result<Self> {
        if cookie.trim().is_empty() {
            bail!("Log in to AO3 in Settings first.");
        }
        let agent: Agent = Agent::config_builder().http_status_as_error(false).max_redirects(0).timeout_global(Some(Duration::from_secs(60))).build().into();
        let uri: ureq::http::Uri = AO3.home.parse()?;
        let mut jar = agent.cookie_jar_lock();
        for c in cookie.split(';').map(str::trim).filter(|c| !c.is_empty()) {
            jar.insert(ureq::Cookie::parse(c.to_string(), &uri)?, &uri)?;
        }
        jar.release();
        Ok(Self(agent))
    }

    fn status(resp: &ureq::http::Response<ureq::Body>) -> Result<u16> {
        let status = resp.status().as_u16();
        if status == 429 || status >= 500 {
            bail!("AO3 is busy (HTTP {status}). Try again in a minute.");
        }
        Ok(status)
    }

    /// A page of the logged-in user's, with the form token AO3 put in it.
    fn form_page(&self, path: &str) -> Result<(String, scraper::Html)> {
        let mut resp = self.0.get(&format!("{}{path}", AO3.home)).header("User-Agent", USER_AGENT).call().context("AO3 unreachable")?;
        let status = Self::status(&resp)?;
        let page = scraper::Html::parse_document(&resp.body_mut().read_to_string()?);
        let logged_in = page.select(&scraper::Selector::parse("body.logged-in").unwrap()).next().is_some();
        if status != 200 || !logged_in {
            bail!("{}", if logged_in || status == 404 { format!("AO3 couldn't open that page (HTTP {status}).") } else { "Your AO3 log-in has expired. Log in again in Settings.".into() });
        }
        let token = page.select(&scraper::Selector::parse("meta[name=csrf-token]").unwrap()).next().and_then(|m| m.value().attr("content")).map(String::from);
        Ok((token.ok_or_else(|| anyhow!("AO3's pages have changed; Fander can't post there for now."))?, page))
    }

    fn post(&self, path: &str, token: &str, form: &[(&str, &str)]) -> Result<(u16, String)> {
        let mut fields = vec![("authenticity_token", token)];
        fields.extend_from_slice(form);
        let mut resp = self.0.post(&format!("{}{path}", AO3.home)).header("User-Agent", USER_AGENT).header("X-CSRF-Token", token).send_form(fields).context("AO3 unreachable")?;
        Ok((Self::status(&resp)?, resp.body_mut().read_to_string()?))
    }

    /// AO3 redirects after a form it took; otherwise it shows the form again with what was wrong.
    fn expect_redirect(&self, (status, body): (u16, String)) -> Result<()> {
        if (300..400).contains(&status) {
            return Ok(());
        }
        let page = scraper::Html::parse_document(&body);
        let why = page.select(&scraper::Selector::parse("#error, .flash.error, .error").unwrap()).next().map(|e| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "));
        bail!("{}", why.filter(|w| !w.is_empty()).unwrap_or_else(|| format!("AO3 didn't take it (HTTP {status}).")))
    }
}

/// The ratings a search can ask for on every site, mildest first.
pub const RATINGS: [&str; 4] = ["General", "Teen", "Mature", "Explicit"];

/// AO3's ratings, for searches of AO3 alone: "Not Rated" and then `RATINGS`.
pub const AO3_RATINGS: [&str; 5] = ["Not Rated", "General", "Teen", "Mature", "Explicit"];

/// AO3's archive warnings: label and search id. Several picked find works with all of them.
pub const WARNINGS: [(&str, &str); 6] = [
    ("Chose not to warn", "14"),
    ("No warnings apply", "16"),
    ("Graphic violence", "17"),
    ("Major character death", "18"),
    ("Rape/Non-con", "19"),
    ("Underage sex", "20"),
];

/// AO3's categories: label and search id. Several picked find works with all of them.
pub const CATEGORIES: [(&str, &str); 6] = [("F/F", "116"), ("F/M", "22"), ("Gen", "21"), ("M/M", "23"), ("Multi", "2246"), ("Other", "24")];

/// Finished or not: label and AO3's value.
pub const COMPLETION: [(&str, &str); 3] = [("Any", ""), ("Complete", "T"), ("In progress", "F")];

/// What to search for. Empty fields are left out. Fields marked "AO3 only" (and the AO3-only
/// values of shared fields) are cleared by `for_sites` when another site is searched too.
#[derive(Debug, Clone, Default)]
pub struct Search {
    /// Free text: titles, summaries, authors, tags.
    pub words: String,
    /// Words in the title (AO3 only).
    pub title: String,
    /// Creator names, comma-separated (AO3 only).
    pub creators: String,
    pub fandom: String,
    /// Ships, comma-separated, e.g. "Hatake Kakashi/Umino Iruka".
    pub relationship: String,
    /// Comma-separated.
    pub characters: String,
    /// Comma-separated tags of any kind.
    pub tags: String,
    /// One of `RATINGS`, or "Not Rated" (`AO3_RATINGS`, AO3 only); empty = any.
    pub rating: String,
    /// A value of `COMPLETION`: "" any, "T" complete, "F" in progress.
    pub complete: String,
    /// One-chapter works only (AO3 only).
    pub single_chapter: bool,
    /// Ids of `WARNINGS` and of `CATEGORIES` (AO3 only).
    pub warnings: Vec<String>,
    pub categories: Vec<String>,
    /// A column of `SORTS`, or of `AO3_SORTS` (AO3 only).
    pub sort: String,
    /// A value of `SORT_DIRECTIONS` (AO3 only); empty lets AO3 pick.
    pub sort_direction: String,
    /// Tags of any kind to leave out (AO3 names, comma-separated).
    pub exclude: String,
    /// A code of `LANGUAGES`, or of `AO3_LANGUAGES` (AO3 only); empty = any (Wattpad then shows English, its default).
    pub language: String,
    /// Words: a range of `LENGTHS`, or any typed one (see `number_range`, AO3 only); empty = any.
    pub length: String,
    /// Hits, kudos, comments and bookmarks as ranges (see `number_range`), AO3 only.
    pub hits: String,
    pub kudos: String,
    pub comments: String,
    pub bookmarks: String,
    /// When last updated, e.g. "< 2 weeks" (see `date_range`), AO3 only.
    pub updated: String,
    /// AO3 crossovers (AO3 only): "" included, "F" left out, "T" only.
    pub crossover: String,
    /// Authors to hide, and words that hide a work when its title or summary has them (comma-separated).
    pub hide_authors: String,
    pub hide_words: String,
}

/// Languages a search can ask for: label, AO3 code, Wattpad id (Português is Brazilian on AO3).
pub const LANGUAGES: [(&str, &str, u32); 14] = [
    ("English", "en", 1),
    ("Español", "es", 5),
    ("Português", "ptBR", 6),
    ("Français", "fr", 2),
    ("Deutsch", "de", 4),
    ("Italiano", "it", 3),
    ("Русский", "ru", 7),
    ("Polski", "pl", 14),
    ("Bahasa Indonesia", "id", 20),
    ("Tiếng Việt", "vi", 19),
    ("Türkçe", "tr", 23),
    ("中文", "zh", 12),
    ("日本語", "ja", 9),
    // shortcut: named in English because the desktop's fonts can't compose Hangul (한국어 shows as loose letters).
    ("Korean", "ko", 10),
];

/// Every language AO3 has, in its search form's order: label and AO3 code (AO3 only; `LANGUAGES`
/// are the ones Wattpad has too). Labels are AO3's, in the language itself, followed by the English
/// name when that differs, so a search for "Dutch" finds "Nederlands"; some scripts need fonts a
/// desktop may lack.
pub const AO3_LANGUAGES: [(&str, &str); 168] = [
    ("af Soomaali (Somali)", "so"),
    ("Afrikaans", "afr"),
    ("𒀝𒅗𒁺𒌑 (Akkadian)", "akk"),
    ("العربية (Arabic)", "ar"),
    ("American Sign Language", "ase"),
    ("𓂋𓏺𓈖 𓆎𓅓𓏏𓊖 (Ancient Egyptian)", "egy"),
    ("Ἑλληνικὴ φωνή (Ancient Greek)", "grc"),
    ("Anishinaabemowin (Ojibwe)", "oji"),
    ("ܐܪܡܝܐ | ארמיא (Aramaic)", "arc"),
    ("հայերեն (Armenian)", "hy"),
    ("asturianu", "ast"),
    ("Aynu itak | アイヌ イタㇰ (Ainu)", "ain"),
    ("Azərbaycan dili | آذربایجان دیلی (Azerbaijani)", "azj"),
    ("Bahasa Indonesia (Indonesian)", "id"),
    ("Bahasa Malaysia", "ms"),
    ("Български (Bulgarian)", "bg"),
    ("বাংলা (Bengali)", "bn"),
    ("Basa Jawa (Javanese)", "jv"),
    ("ᮘᮞ ᮞᮥᮔ᮪ᮓ | Basa Sunda (Sundanese)", "sun"),
    ("Башҡорт теле (Bashkir)", "ba"),
    ("беларуская (Belarusian)", "be"),
    ("Boarisch (Bavarian)", "bar"),
    ("Bosanski (Bosnian)", "bos"),
    ("Brezhoneg (Breton)", "br"),
    ("British Sign Language", "bfi"),
    ("Буряад хэлэн | ᠪᠤᠷᠢᠶᠠᠳ ᠮᠣᠩᠭᠣᠯ ᠬᠡᠯᠡ (Buryat)", "bua"),
    ("Català (Catalan)", "ca"),
    ("Cebuano", "ceb"),
    ("Čeština (Czech)", "cs"),
    ("Chinuk Wawa", "chn"),
    ("Чӑваш чӗлхи (Chuvash)", "chv"),
    ("Creolese (Guyanese Creole)", "gyn"),
    ("Cymraeg (Welsh)", "cy"),
    ("Dansk (Danish)", "da"),
    ("Deutsch (German)", "de"),
    ("ދިވެހި (Dhivehi)", "div"),
    ("eesti keel (Estonian)", "et"),
    ("Ελληνικά (Greek)", "el"),
    ("𒅴𒂠 (Sumerian)", "sux"),
    ("Eald Englisċ (Old English)", "ang"),
    ("English", "en"),
    ("Español (Spanish)", "es"),
    ("Esperanto", "eo"),
    ("Euskara (Basque)", "eu"),
    ("فارسی (Persian)", "fa"),
    ("Filipino", "fil"),
    ("Finuʼ Chamorro", "cha"),
    ("Vlaams Nederlands (Flemish)", "nld"),
    ("Français (French)", "fr"),
    ("Friisk (North Frisian)", "frr"),
    ("Frysk (West Frisian)", "fry"),
    ("Furlan (Friulian)", "fur"),
    ("Gaeilge (Irish)", "ga"),
    ("Gàidhlig (Scottish Gaelic)", "gd"),
    ("Galego (Galician)", "gl"),
    ("𐌲𐌿𐍄𐌹𐍃𐌺𐌰 (Gothic)", "got"),
    ("Korean", "ko"),
    ("Hausa | هَرْشَن هَوْسَ", "hau"),
    ("हिन्दी (Hindi)", "hi"),
    ("Hmoob dawb (White Hmong)", "mww"),
    ("Hrvatski (Croatian)", "hr"),
    ("ʻŌlelo Hawaiʻi (Hawaiian)", "haw"),
    ("Interlingua", "ia"),
    ("isiZulu", "zu"),
    ("Íslenska (Icelandic)", "is"),
    ("Italiano", "it"),
    ("עברית (Hebrew)", "he"),
    ("Kalaallisut (Greenlandic)", "kal"),
    ("Хальмг Өөрдин келн (Kalmyk)", "xal"),
    ("Kanienʼkéha (Mohawk)", "moh"),
    ("ಕನ್ನಡ (Kannada)", "kan"),
    ("ქართული (Georgian)", "kat"),
    ("Kernewek (Cornish)", "cor"),
    ("ភាសាខ្មែរ (Khmer)", "khm"),
    ("Khuzdul", "qkz"),
    ("Kiswahili", "sw"),
    ("kreyòl ayisyen (Haitian Creole)", "ht"),
    ("Kurdî | کوردی (Kurdish)", "ku"),
    ("Кыргызча (Kyrgyz)", "kir"),
    ("Ladino / לאדינו", "lad"),
    ("Langue des signes québécoise (Quebec Sign Language)", "fcs"),
    ("Latviešu valoda (Latvian)", "lv"),
    ("Lëtzebuergesch (Luxembourgish)", "lb"),
    ("Lietuvių kalba (Lithuanian)", "lt"),
    ("Lingua latina", "la"),
    ("Magyar (Hungarian)", "hu"),
    ("македонски (Macedonian)", "mk"),
    ("മലയാളം (Malayalam)", "ml"),
    ("Malti (Maltese)", "mt"),
    ("ᠮᠠᠨᠵᡠ ᡤᡳᠰᡠᠨ (Manchu)", "mnc"),
    ("Mando'a", "qmd"),
    ("मराठी (Marathi)", "mr"),
    ("Mi'kmaq", "mic"),
    ("Middel Englisch (Middle English)", "enm"),
    ("Mikisúkî (Mikasuki)", "mik"),
    ("Moob leeg (Green Hmong)", "hnj"),
    ("ᠮᠣᠩᠭᠣᠯ ᠪᠢᠴᠢᠭ᠌ | Монгол Кирилл үсэг (Mongolian)", "mon"),
    ("မြန်မာဘာသာ (Burmese)", "my"),
    ("Lìʼfya leNaʼvi (Na'vi)", "qnv"),
    ("Nāhuatl (Nahuatl)", "nah"),
    ("Nawat (Pipil)", "ppl"),
    ("Nederlands (Dutch)", "nl"),
    ("日本語 (Japanese)", "ja"),
    ("Norsk (Norwegian)", "no"),
    ("Нохчийн мотт (Chechen)", "ce"),
    ("O’odham Ñiok (O'odham)", "ood"),
    ("لسان عثمانى (Ottoman Turkish)", "ota"),
    ("پښتو (Pashto)", "ps"),
    ("Pennsilfaanisch Deitsch (Pennsylvania Dutch)", "pdc"),
    ("Plattdüütsch (Low German)", "nds"),
    ("Polski (Polish)", "pl"),
    ("Português brasileiro (Brazilian Portuguese)", "ptBR"),
    ("Português europeu (European Portuguese)", "ptPT"),
    ("Pulaar (Fula)", "fuc"),
    ("ਪੰਜਾਬੀ (Punjabi)", "pa"),
    ("qazaqşa | қазақша (Kazakh)", "kaz"),
    ("Quenya", "qya"),
    ("Română (Romanian)", "ro"),
    ("RRomani Ćhib", "rom"),
    ("Русский (Russian)", "ru"),
    ("Sámi", "smi"),
    ("саха тыла (Yakut)", "sah"),
    ("Scots", "sco"),
    ("Shqip (Albanian)", "sq"),
    ("Sindarin", "sjn"),
    ("සිංහල (Sinhala)", "si"),
    ("Slovenčina (Slovak)", "sk"),
    ("Slovenščina (Slovenian)", "slv"),
    ("Slověnьskъ Językъ (Old Church Slavonic)", "sla"),
    ("Sprēkō Þiudiskō (Proto-Germanic)", "gem"),
    ("Српски (Serbian)", "sr"),
    ("suomi (Finnish)", "fi"),
    ("Svenska (Swedish)", "sv"),
    ("தமிழ் (Tamil)", "ta"),
    ("te reo Māori (Maori)", "mri"),
    ("తెలుగు (Telugu)", "tel"),
    ("ትግርኛ (Tigrinya)", "tir"),
    ("ไทย (Thai)", "th"),
    ("Thermian", "tqx"),
    ("བོད་སྐད་ (Tibetan)", "bod"),
    ("Tiếng Việt (Vietnamese)", "vi"),
    ("ϯⲙⲉⲧⲣⲉⲙⲛ̀ⲭⲏⲙⲓ (Coptic)", "cop"),
    ("tlhIngan-Hol (Klingon)", "tlh"),
    ("Tok Pisin", "tpi"),
    ("toki pona", "tok"),
    ("Trinidadian Creole", "trf"),
    ("τσακώνικα (Tsakonian)", "tsd"),
    ("ᏣᎳᎩ ᎦᏬᏂᎯᏍᏗ (Cherokee)", "chr"),
    ("Türkçe (Turkish)", "tr"),
    ("Українська (Ukrainian)", "uk"),
    ("Unangam Tunuu (Aleut)", "ale"),
    ("Uncategorized Constructed Languages", "qlq"),
    ("اُردُو (Urdu)", "urd"),
    ("ئۇيغۇر تىلى (Uyghur)", "uig"),
    ("O'zbekcha (Uzbek)", "uzb"),
    ("Volapük", "vol"),
    ("Walon (Walloon)", "wln"),
    ("יידיש (Yiddish)", "yi"),
    ("maayaʼ tʼàan (Yucatec Maya)", "yua"),
    ("къырымтатар тили | qırımtatar tili (Crimean Tatar)", "crh"),
    ("татар теле (Tatar)", "tat"),
    ("Эрзянь кель (Erzya)", "myv"),
    ("አማርኛ (Amharic)", "amh"),
    ("中文-吴语 (Wu Chinese)", "wuu"),
    ("中文-客家话 (Hakka Chinese)", "hak"),
    ("中文-广东话 粵語 (Cantonese)", "yue"),
    ("中文-普通话 國語 (Mandarin Chinese)", "zh"),
    ("中文-闽南话 臺語 (Hokkien)", "nan"),
];

/// Lengths a search can ask for: label and AO3 word-count range.
pub const LENGTHS: [(&str, &str); 5] = [("Any", ""), ("Under 10k", "<10000"), ("10k–50k", "10000-50000"), ("50k–100k", "50000-100000"), ("Over 100k", ">100000")];

/// AO3's crossover choices: label and value.
pub const CROSSOVERS: [(&str, &str); 3] = [("Include", ""), ("Leave out", "F"), ("Only", "T")];

impl Search {
    /// Nothing to search for: no words, title, creators or tags, and no filter (AO3 takes a search
    /// on filters alone; Wattpad needs words, so it finds nothing then).
    pub fn is_empty(&self) -> bool {
        [&self.words, &self.title, &self.creators, &self.fandom, &self.relationship, &self.characters, &self.tags].iter().all(|f| f.trim().is_empty()) && !self.filtered()
    }

    /// What is sent when searching `sites` at once: everything for AO3 alone; with another site
    /// too, only what every site applies. The AO3-only values stay in `self` for when AO3 is
    /// searched alone again, and the returned search is the one to count active filters on.
    pub fn for_sites(&self, sites: &[SearchSite]) -> Search {
        let mut q = self.clone();
        if sites.iter().all(|s| *s == SearchSite::Ao3) {
            return q;
        }
        for f in [&mut q.title, &mut q.creators, &mut q.sort_direction, &mut q.hits, &mut q.kudos, &mut q.comments, &mut q.bookmarks, &mut q.updated, &mut q.crossover] {
            f.clear();
        }
        q.single_chapter = false;
        q.warnings.clear();
        q.categories.clear();
        if !RATINGS.contains(&q.rating.as_str()) {
            q.rating.clear();
        }
        if !SORTS.iter().any(|s| s.1 == q.sort) {
            q.sort.clear();
        }
        if !LANGUAGES.iter().any(|l| l.1 == q.language) {
            q.language.clear();
        }
        // A typed length is AO3 only; the `LENGTHS` ranges are shared.
        if !LENGTHS.iter().any(|l| l.1 == q.length) {
            q.length.clear();
        }
        q
    }

    /// Any filter set that narrows the works found (not words, tags, order or what the user hides).
    fn filtered(&self) -> bool {
        let fields = [&self.rating, &self.complete, &self.exclude, &self.language, &self.length, &self.hits, &self.kudos, &self.comments, &self.bookmarks, &self.updated, &self.crossover];
        fields.iter().any(|f| !f.trim().is_empty()) || self.single_chapter || !self.warnings.is_empty() || !self.categories.is_empty()
    }

    /// False for a work the user's own filters hide: hidden authors and words on every site, and on
    /// Wattpad the filters it can't apply itself (left-out tags, length, rating, in progress).
    fn keeps(&self, w: &StoryInfo, wattpad: bool) -> bool {
        let list = |f: &str| f.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
        let authors = w.author.to_lowercase();
        if list(&self.hide_authors).iter().any(|a| authors.split(", ").any(|x| x == a)) {
            return false;
        }
        let text = format!("{} {}", w.title, w.summary).to_lowercase();
        if list(&self.hide_words).iter().any(|word| text.contains(word.as_str())) {
            return false;
        }
        if !wattpad {
            return true;
        }
        // Wattpad tags are lowercase without spaces: "Major Character Death" is "majorcharacterdeath".
        let tags: Vec<String> = w.tags.iter().map(|t| t.to_lowercase()).collect();
        if list(&self.exclude).iter().any(|x| tags.contains(&plain_tag(x).replace(' ', ""))) {
            return false;
        }
        let range = number_range(&self.length).unwrap_or_default();
        let (min, max) = match range.as_str() {
            "" => (0, u64::MAX),
            l if l.starts_with('<') => (0, l[1..].parse().unwrap_or(u64::MAX).saturating_sub(1)),
            l if l.starts_with('>') => (l[1..].parse::<u64>().unwrap_or(0) + 1, u64::MAX),
            l => l.split_once('-').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).unwrap_or_else(|| (l.parse().unwrap_or(0), l.parse().unwrap_or(u64::MAX))),
        };
        if !(min..=max).contains(&w.words) {
            return false;
        }
        // Wattpad's own filter only keeps complete stories.
        if self.complete == "F" && w.status == "Complete" {
            return false;
        }
        // Wattpad only marks stories mature or not.
        RATINGS.iter().position(|r| *r == self.rating).is_none_or(|i| (w.rating == "Mature") == (i >= 2))
    }
}

/// A number range as people type it, in AO3's syntax: "1,000-5,000" is "1000-5000", "1000+" and
/// ">= 1000" are ">999", "> 1000" is ">1000", "<2k" is "<2000", "10k" is "10000" (AO3 reads a lone
/// number as exactly that). Some("") when nothing is typed; None when it isn't a number or range.
pub fn number_range(text: &str) -> Option<String> {
    let t: String = text.to_lowercase().replace(['–', '—'], "-").chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    let num = |s: &str| -> Option<u64> {
        let (n, times) = s.strip_suffix('k').map_or((s, 1.0), |n| (n, 1000.0));
        let v: f64 = n.parse().ok()?;
        (v.is_finite() && v >= 0.0 && (times > 1.0 || v.fract() == 0.0) && n.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| (v * times).round() as u64)
    };
    // AO3 has only strict "<" and ">".
    let above = |n: u64| n.checked_sub(1).map_or(String::new(), |m| format!(">{m}"));
    Some(if t.is_empty() {
        t
    } else if let Some(n) = t.strip_suffix('+') {
        above(num(n)?)
    } else if let Some(n) = t.strip_prefix(">=") {
        above(num(n)?)
    } else if let Some(n) = t.strip_prefix("<=") {
        format!("<{}", num(n)? + 1)
    } else if let Some(n) = t.strip_prefix('>') {
        format!(">{}", num(n)?)
    } else if let Some(n) = t.strip_prefix('<') {
        format!("<{}", num(n)?)
    } else if let Some((a, b)) = t.split_once('-') {
        let (a, b) = (num(a)?, num(b)?);
        format!("{}-{}", a.min(b), a.max(b))
    } else {
        num(&t)?.to_string()
    })
}

/// A time range as people type it, in AO3's syntax for "Date updated": "< 2 weeks" (newer than
/// that), "> 1 year ago" (older), "1-2 years", "3 days" (that day), with hours, days, weeks, months
/// or years. Tidied ("<2 Weeks ago" is "<2 weeks"). Some("") when nothing is typed; None when AO3
/// wouldn't understand it.
pub fn date_range(text: &str) -> Option<String> {
    let t = text.trim().to_lowercase().replace(['–', '—'], "-");
    let t = t.strip_suffix("ago").unwrap_or(&t).trim();
    if t.is_empty() {
        return Some(String::new());
    }
    let (op, rest) = match t.chars().next()? {
        c @ ('<' | '>') => (c.to_string(), t[1..].trim_start()),
        _ => (String::new(), t),
    };
    let (amount, unit) = rest.split_at(rest.find(|c: char| c.is_ascii_alphabetic())?);
    let unit = unit.trim();
    let unit = unit.strip_suffix('s').unwrap_or(unit);
    let amount: String = amount.chars().filter(|c| !c.is_whitespace()).collect();
    let digits = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit());
    let ok = ["hour", "day", "week", "month", "year"].contains(&unit)
        && match amount.split_once('-') {
            Some((a, b)) => op.is_empty() && digits(a) && digits(b),
            None => digits(&amount),
        };
    ok.then(|| format!("{op}{amount} {unit}{}", if amount == "1" { "" } else { "s" }))
}

/// What Wattpad is asked (one box, every word must match): the user's words, the plain names of
/// fandoms and tags, and one name per person in relationships and characters. Wattpad stories use
/// first names: Kakashi/Iruka finds 1,088 as "kakashi iruka", 122 as "Hatake Kakashi Umino Iruka".
/// Which name is the first one isn't known ("Draco Malfoy", "Hatake Kakashi"), so with `probe`
/// each choice is tried and the one Wattpad finds most for wins (726 for "hatake umino"); without,
/// an earlier winner or everyone's first name. Winners are kept until the app closes.
fn wattpad_words(q: &Search, probe: bool) -> String {
    static CHOSEN: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let tags = |f: &String| f.split(',').map(str::to_string).collect::<Vec<_>>();
    let mut base: Vec<String> = q.words.split_whitespace().map(String::from).collect();
    base.extend([&q.fandom, &q.tags].into_iter().flat_map(tags).map(|t| plain_tag(&t)));
    let people: Vec<Vec<String>> = [&q.relationship, &q.characters]
        .into_iter()
        .flat_map(tags)
        .flat_map(|t| plain_parts(&t))
        // "Original Female Character(s)" stands for nobody in particular.
        .filter(|p| !p.starts_with("Original "))
        .map(|p| p.split_whitespace().filter(|n| n.chars().count() > 1 && !n.ends_with('.')).map(String::from).collect::<Vec<_>>())
        .filter(|names| !names.is_empty())
        .collect();
    let key = format!("{base:?}{people:?}");
    if let Some((_, words)) = CHOSEN.lock().unwrap().iter().find(|(k, _)| *k == key) {
        return words.clone();
    }
    let line = |pick: &[usize]| distinct(base.iter().cloned().chain(people.iter().zip(pick).map(|(names, i)| names[*i].clone())));
    let first = line(&vec![0; people.len()]);
    // Every choice of names, up to 8 (a ship of two plus one character).
    let mut picks: Vec<Vec<usize>> = vec![vec![]];
    for names in &people {
        picks = picks.into_iter().flat_map(|p| (0..names.len()).map(move |i| [p.clone(), vec![i]].concat())).collect();
    }
    if !probe || picks.len() < 2 || picks.len() > 8 {
        return first;
    }
    let lines: Vec<String> = picks.iter().map(|p| line(p)).collect();
    let totals: Vec<u64> = std::thread::scope(|s| {
        let asks: Vec<_> = lines
            .iter()
            .map(|l| {
                s.spawn(move || {
                    let url = format!("https://www.wattpad.com/v4/search/stories?query={}&limit=1&fields=total", encode(l));
                    get(&agent(), &url, None).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()?["total"].as_u64()).unwrap_or(0)
                })
            })
            .collect();
        asks.into_iter().map(|a| a.join().unwrap_or(0)).collect()
    });
    // Ties (or no answers) keep the first names.
    let best = (0..lines.len()).rev().max_by_key(|i| totals[*i]).map_or(first, |i| lines[i].clone());
    CHOSEN.lock().unwrap().push((key, best.clone()));
    best
}

/// Words joined once each, ignoring case.
fn distinct(words: impl Iterator<Item = String>) -> String {
    let mut seen: Vec<String> = vec![];
    for w in words.collect::<Vec<_>>().iter().flat_map(|w| w.split_whitespace()) {
        if !seen.iter().any(|s| s.eq_ignore_ascii_case(w)) {
            seen.push(w.to_string());
        }
    }
    seen.join(" ")
}

/// An AO3 tag name without what only tells tags apart: "Harry Potter - J. K. Rowling",
/// "Naruto (Anime & Manga)" and "僕のヒーローアカデミア | My Hero Academia" lose the author, the
/// parentheses and all but the last name.
fn plain_tag(name: &str) -> String {
    plain_parts(name).join(" ")
}

/// `plain_tag` for each person in a ship ("A/B", "A & B") on their own.
fn plain_parts(name: &str) -> Vec<String> {
    without_parens(name).split(['/', '&']).map(last_name).filter(|part| !part.is_empty()).collect()
}

/// A fandom as readers say it, the same for every site: AO3's "Naruto (Anime & Manga)" and
/// FanFiction.net's "Naruto" are both "Naruto". `fandomName` in library.dart does the same: change both.
pub fn fandom_name(name: &str) -> String {
    Some(last_name(&without_parens(name))).filter(|n| !n.is_empty()).unwrap_or_else(|| name.to_string())
}

/// The last of "a | b" names, without the author after " - ".
fn last_name(name: &str) -> String {
    let last = name.rsplit(" | ").next().unwrap_or(name);
    last.split(" - ").next().unwrap_or(last).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn without_parens(name: &str) -> String {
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
    bare
}

/// The kinds of AO3 tag a search can pick from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    Fandom,
    Relationship,
    Character,
    Freeform,
    /// Any kind (for tags to leave out, which include AO3's warnings).
    Any,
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
    remember(url, names.clone());
    Ok(names)
}

/// Keeps an answer from AO3 on disk (see `known`).
fn remember(key: String, names: Vec<String>) {
    let mut known = known();
    if known.len() >= 2000 {
        known.remove(0);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    known.retain(|(k, ..)| *k != key);
    known.push((key, names, now));
    let _ = std::fs::write(known_file(), serde_json::to_vec(&*known).unwrap_or_default());
}

/// A fandom's most-used tags with how many of its works use each, most first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PopularTags {
    pub relationships: Vec<(String, u64)>,
    pub characters: Vec<(String, u64)>,
    pub freeforms: Vec<(String, u64)>,
}

/// What AO3's own filters list as the top tags of the picked fandoms (comma-separated; 10 of each
/// kind per fandom, merged for crossovers). Read from the fandom's tag page, which a search of the
/// fandom alone loads too, and kept on disk like suggestions, so they show at once next time.
pub fn popular_tags(fandoms: &str, ao3_cookie: Option<&str>) -> Result<PopularTags> {
    let names: Vec<&str> = fandoms.split(',').map(str::trim).filter(|f| !f.is_empty()).collect();
    let each: Vec<Result<PopularTags>> = std::thread::scope(|s| {
        let asks: Vec<_> = names.iter().map(|f| s.spawn(move || fandom_popular(f, ao3_cookie))).collect();
        asks.into_iter().map(|a| a.join().unwrap_or_else(|_| Err(anyhow!("AO3 lookup failed")))).collect()
    });
    if let Some(Err(e)) = each.iter().find(|r| r.is_err()).filter(|_| each.iter().all(Result::is_err)) {
        bail!("{e:#}");
    }
    let found: Vec<PopularTags> = each.into_iter().flatten().collect();
    let merge = |pick: fn(&PopularTags) -> &Vec<(String, u64)>| {
        let mut all: Vec<(String, u64)> = vec![];
        for (name, n) in found.iter().flat_map(|p| pick(p).iter()) {
            match all.iter_mut().find(|(a, _)| a == name) {
                Some((_, total)) => *total += n,
                None => all.push((name.clone(), *n)),
            }
        }
        all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        all.truncate(10);
        all
    };
    Ok(PopularTags { relationships: merge(|p| &p.relationships), characters: merge(|p| &p.characters), freeforms: merge(|p| &p.freeforms) })
}

fn fandom_popular(fandom: &str, ao3_cookie: Option<&str>) -> Result<PopularTags> {
    let url = ao3_tag_page(&Search { fandom: fandom.into(), ..Default::default() }, 1).ok_or_else(|| anyhow!("no fandom"))?;
    let key = format!("{url}#popular");
    // Kept as "r|c|f <tab> name <tab> count" lines in the suggestion store.
    if let Some((_, lines, _)) = known().iter().find(|(k, ..)| *k == key) {
        let mut p = PopularTags::default();
        for line in lines {
            let mut parts = line.splitn(3, '\t');
            let (Some(kind), Some(name), Some(n)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let list = match kind {
                "r" => &mut p.relationships,
                "c" => &mut p.characters,
                _ => &mut p.freeforms,
            };
            list.push((name.to_string(), n.parse().unwrap_or(0)));
        }
        return Ok(p);
    }
    let p = parse_popular(&page(&url, ao3_cookie, " Works in ")?);
    let lines = [("r", &p.relationships), ("c", &p.characters), ("f", &p.freeforms)]
        .iter()
        .flat_map(|(k, list)| list.iter().map(move |(name, n)| format!("{k}\t{name}\t{n}")))
        .collect();
    remember(key, lines);
    Ok(p)
}

/// The "Include" lists of a works page's filter sidebar: "Hatake Kakashi/Umino Iruka (7750)".
fn parse_popular(page: &str) -> PopularTags {
    use scraper::{Html, Selector};
    let doc = Html::parse_document(page);
    let list = |id: &str| -> Vec<(String, u64)> {
        let sel = Selector::parse(&format!("dd#include_{id}_tags label")).unwrap();
        doc.select(&sel)
            .filter_map(|l| {
                let text = l.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
                let (name, n) = text.rsplit_once(" (")?;
                Some((name.to_string(), n.trim_end_matches(')').parse().ok()?))
            })
            .collect()
    };
    PopularTags { relationships: list("relationship"), characters: list("character"), freeforms: list("freeform") }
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
        TagKind::Any => "tag?term=".into(),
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

/// Where a search can look. FanFiction.net refuses apps (Cloudflare), so its stories are added by link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchSite {
    Ao3,
    Wattpad,
}

impl SearchSite {
    pub const ALL: [Self; 2] = [Self::Ao3, Self::Wattpad];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ao3 => AO3.name,
            Self::Wattpad => "Wattpad",
        }
    }

    /// The same search on the site itself, for the browser.
    pub fn url(self, q: &Search) -> String {
        match self {
            Self::Ao3 => otw_search_url(&AO3, q, 1),
            Self::Wattpad => format!("https://www.wattpad.com/search/{}", encode(&wattpad_words(q, false))),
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
    /// Works on this page the user's own filters hid (see `Search::keeps`).
    pub hidden: u64,
}

/// Searches one site, 20 to 25 works per page (`page` is 1-based). Usually about a second each; AO3 can take much longer when busy.
pub fn search(site: SearchSite, q: &Search, page_no: u32, ao3_cookie: Option<&str>) -> Result<SearchPage> {
    let mut found = match site {
        // A lone tag's own page is cached by AO3: 0.16 s where the same search took 7.8 s.
        SearchSite::Ao3 => parse_otw_search(&AO3, &match ao3_tag_page(q, page_no) {
            Some(url) => page(&url, ao3_cookie, " Works in ")?,
            None => page(&otw_search_url(&AO3, q, page_no), ao3_cookie, "works-search region")?,
        }),
        // Wattpad needs words: a search on AO3 filters alone finds nothing there.
        SearchSite::Wattpad if wattpad_words(q, false).is_empty() => SearchPage::default(),
        SearchSite::Wattpad => parse_wattpad_search(&page(&wattpad_search_url(q, page_no), None, "\"stories\"")?)?,
    };
    let before = found.works.len();
    found.works.retain(|w| q.keeps(w, site == SearchSite::Wattpad));
    found.hidden = (before - found.works.len()) as u64;
    Ok(found)
}

/// Where one author's works are listed, page `page`; None for "Anonymous" or no name. `author` is
/// one name as a work shows it: AO3 writes a pseud as "Pseud (user)".
fn author_works_url(site: SearchSite, author: &str, page: u32) -> Option<String> {
    let author = author.trim();
    if author.is_empty() || author == "Anonymous" {
        return None;
    }
    let page = page.max(1);
    Some(match site {
        SearchSite::Ao3 => format!("{}{}/works?page={page}", AO3.home, ao3_user_path(author)),
        SearchSite::Wattpad => format!(
            "https://www.wattpad.com/api/v3/users/{}/stories?offset={}&limit=20&fields=stories({WATTPAD_FIELDS}),total,nextUrl",
            encode(author),
            (page - 1) * 20
        ),
    })
}

/// One page (1-based) of an author's works, newest first, 20 a page. AO3 shows logged-in users
/// the works it hides from guests, as in searches.
pub fn author_works(site: SearchSite, author: &str, page_no: u32, ao3_cookie: Option<&str>) -> Result<SearchPage> {
    let url = author_works_url(site, author, page_no).ok_or_else(|| anyhow!("This work has no author page."))?;
    match site {
        SearchSite::Ao3 => Ok(parse_otw_search(&AO3, &page(&url, ao3_cookie, " Works by ")?)),
        SearchSite::Wattpad => parse_wattpad_search(&page(&url, None, "\"stories\"")?),
    }
}

/// An AO3 name as a work shows it, "user" or "Pseud (user)", as its address on AO3:
/// "/users/user" or "/users/user/pseuds/Pseud".
fn ao3_user_path(author: &str) -> String {
    match author.trim().strip_suffix(')').and_then(|a| a.rsplit_once(" (")) {
        Some((pseud, user)) => format!("/users/{}/pseuds/{}", encode(user), encode(pseud)),
        None => format!("/users/{}", encode(author)),
    }
}

/// The AO3 user a name belongs to: "user" for "Pseud (user)".
fn user_of(author: &str) -> &str {
    let author = author.trim();
    author.strip_suffix(')').and_then(|a| a.rsplit_once(" (")).map_or(author, |(_, user)| user)
}

/// `%XX` escapes in a link (pseud names) back to text.
fn decode(v: &str) -> String {
    let (b, mut out, mut i) = (v.as_bytes(), vec![], 0);
    while i < b.len() {
        if b[i] == b'%'
            && let Some(x) = v.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(x);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A list of works on a site: an AO3 collection, series, user's bookmarks or author's works, the
/// logged-in user's own AO3 lists, or a Wattpad reading list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListRef {
    Collection(String),
    Series(u64),
    /// A user's public bookmarks, or a pseud's ("Pseud (user)"); private ones too for the
    /// logged-in user's own.
    Bookmarks(String),
    Wattpad(u64),
    /// An AO3 author's works: a name as a work shows it ("Pseud (user)" for a pseud).
    Author(String),
    /// The logged-in user's Marked for Later list, reading history and the works they subscribe
    /// to, by their user name. These need their AO3 log-in and are always asked fresh.
    MarkedForLater(String),
    History(String),
    Subscriptions(String),
}

impl ListRef {
    /// The list a link points to, if it is one (any page or sub-page of it).
    pub fn parse(url: &str) -> Option<Self> {
        let url = url.trim();
        let rest = url.split_once("://").map_or(url, |x| x.1);
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = host.trim_start_matches("www.");
        let later = path.split_once('?').is_some_and(|(_, q)| q.split(['&', '#']).any(|p| p == "show=to-read"));
        let path = path.split(['?', '#']).next().unwrap_or("");
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let digits = |s: &str| s.split(|c: char| !c.is_ascii_digit()).next().and_then(|d| d.parse().ok());
        let pseud = |user: &str, pseud: &str| format!("{} ({user})", decode(pseud));
        match (host, parts.as_slice()) {
            ("archiveofourown.org", ["collections", name, ..]) => Some(Self::Collection(name.to_string())),
            ("archiveofourown.org", ["series", id, ..]) => digits(id).map(Self::Series),
            ("archiveofourown.org", ["users", user, "pseuds", p, "bookmarks"]) => Some(Self::Bookmarks(pseud(user, p))),
            ("archiveofourown.org", ["users", user, .., "bookmarks"]) => Some(Self::Bookmarks(user.to_string())),
            ("archiveofourown.org", ["users", user, "readings"]) if later => Some(Self::MarkedForLater(user.to_string())),
            ("archiveofourown.org", ["users", user, "readings"]) => Some(Self::History(user.to_string())),
            ("archiveofourown.org", ["users", user, "subscriptions"]) => Some(Self::Subscriptions(user.to_string())),
            ("archiveofourown.org", ["users", user, "pseuds", p] | ["users", user, "pseuds", p, "works"]) => Some(Self::Author(pseud(user, p))),
            ("archiveofourown.org", ["users", user] | ["users", user, "works" | "profile"]) => Some(Self::Author(user.to_string())),
            ("wattpad.com", ["list", id, ..]) => digits(id).map(Self::Wattpad),
            _ => None,
        }
    }

    /// The list's own page, for the browser; also names a downloaded list's group.
    pub fn url(&self) -> String {
        match self {
            Self::Collection(name) => format!("{}/collections/{name}", AO3.home),
            Self::Series(id) => format!("{}/series/{id}", AO3.home),
            Self::Bookmarks(name) => format!("{}{}/bookmarks", AO3.home, ao3_user_path(name)),
            Self::Wattpad(id) => format!("https://www.wattpad.com/list/{id}"),
            Self::Author(name) => format!("{}{}/works", AO3.home, ao3_user_path(name)),
            Self::MarkedForLater(user) => format!("{}/users/{}/readings?show=to-read", AO3.home, encode(user)),
            Self::History(user) => format!("{}/users/{}/readings", AO3.home, encode(user)),
            Self::Subscriptions(user) => format!("{}/users/{}/subscriptions?type=works", AO3.home, encode(user)),
        }
    }

    pub fn site(&self) -> SearchSite {
        if matches!(self, Self::Wattpad(_)) { SearchSite::Wattpad } else { SearchSite::Ao3 }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Collection(_) => "Collection",
            Self::Series(_) => "Series",
            Self::Bookmarks(_) => "Bookmarks",
            Self::Wattpad(_) => "Reading list",
            Self::Author(_) => "Author",
            Self::MarkedForLater(_) => "Marked for later",
            Self::History(_) => "History",
            Self::Subscriptions(_) => "Subscriptions",
        }
    }
}

/// One page of a list: its name and owner, and the works.
#[derive(Debug, Clone, Default)]
pub struct ListPage {
    pub name: String,
    pub owner: String,
    pub page: SearchPage,
    /// Whether the logged-in user subscribes to this series or author, when the page shows it
    /// (logged in); None otherwise.
    pub subscribed: Option<bool>,
}

/// One page (1-based, 20 works) of a list, in the list's own order. AO3 shows logged-in users the
/// works it hides from guests, as in searches. The user's own lists (and bookmarks asked with the
/// log-in) are never kept, so they are fresh after an action or on asking again; AO3 doesn't count
/// their works (`total` is 0), and subscribed works have only a title and author. `ao3_user` is the
/// logged-in user's name: an expired log-in fails their own lists (Bookmarks too, which would
/// silently lose the private ones) but not others' bookmarks, which AO3 shows everyone.
pub fn list_works(list: &ListRef, page_no: u32, ao3_cookie: Option<&str>, ao3_user: Option<&str>) -> Result<ListPage> {
    let page_no = page_no.max(1);
    let url = match list {
        ListRef::Collection(_) => format!("{}/works?page={page_no}", list.url()),
        ListRef::Wattpad(id) => {
            let stories = page(
                &format!("https://www.wattpad.com/api/v3/lists/{id}/stories?limit=20&offset={}&fields=stories({WATTPAD_FIELDS}),total,nextUrl", (page_no - 1) * 20),
                None,
                "\"stories\"",
            )?;
            let about: serde_json::Value = serde_json::from_str(&page(&format!("https://www.wattpad.com/api/v3/lists/{id}?fields=id,name,user(name)"), None, "\"name\"")?)?;
            let text = |v: &serde_json::Value| v.as_str().unwrap_or("").trim().to_string();
            return Ok(ListPage { name: text(&about["name"]), owner: text(&about["user"]["name"]), page: parse_wattpad_search(&stories)?, subscribed: None });
        }
        _ => {
            let url = list.url();
            format!("{url}{}page={page_no}", if url.contains('?') { '&' } else { '?' })
        }
    };
    let body = match (own_list(list, ao3_cookie, ao3_user), ao3_cookie) {
        (true, _) => mine(&url, ao3_cookie)?,
        // Bookmarks show "Saved" for the user's own: asked fresh, so a new bookmark shows at once.
        (false, Some(c)) if matches!(list, ListRef::Bookmarks(_)) => String::from_utf8_lossy(&get(&agent(), &url, Some(c))?).into_owned(),
        _ => page(&url, ao3_cookie, "</html>")?,
    };
    let doc = scraper::Html::parse_document(&body);
    let sel = |s: &str| scraper::Selector::parse(s).unwrap();
    let clean = |e: scraper::ElementRef| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let heading = doc.select(&sel("h2.heading")).next().map(clean).unwrap_or_default();
    let (name, owner) = match list {
        // "1 - 20 of 345 Works in Yuletide"
        ListRef::Collection(id) => (heading.split_once(" Works in ").map_or(id.clone(), |x| x.1.to_string()), String::new()),
        ListRef::Series(_) => (heading.clone(), doc.select(&sel("dl.series.meta a[rel=author]")).map(clean).collect::<Vec<_>>().join(", ")),
        ListRef::Bookmarks(user) => (format!("Bookmarks by {user}"), user.clone()),
        ListRef::Author(name) => (format!("Works by {name}"), name.clone()),
        ListRef::MarkedForLater(user) => ("Marked for later".into(), user.clone()),
        ListRef::History(user) => ("History".into(), user.clone()),
        ListRef::Subscriptions(user) => ("Subscribed works".into(), user.clone()),
        ListRef::Wattpad(_) => unreachable!(),
    };
    let found = if matches!(list, ListRef::Subscriptions(_)) { subscribed_works(&body) } else { parse_otw_search(&AO3, &body) };
    let subscribed = if matches!(list, ListRef::Series(_) | ListRef::Author(_)) { subscription_form(&doc).map(|f| f.2) } else { None };
    Ok(ListPage { name, owner, page: found, subscribed })
}

/// One of the logged-in user's own AO3 pages. Never kept: always as it is now, and gone with the
/// log-in. A page AO3 shows logged out means the log-in has expired.
/// Lists that only the logged-in user sees in full: an expired log-in must be an error there.
fn own_list(list: &ListRef, ao3_cookie: Option<&str>, ao3_user: Option<&str>) -> bool {
    match list {
        ListRef::MarkedForLater(_) | ListRef::History(_) | ListRef::Subscriptions(_) => true,
        ListRef::Bookmarks(name) => ao3_cookie.is_some() && ao3_user.is_some_and(|u| !u.is_empty() && u == name),
        _ => false,
    }
}

fn mine(url: &str, ao3_cookie: Option<&str>) -> Result<String> {
    let cookie = ao3_cookie.filter(|c| !c.trim().is_empty()).ok_or_else(|| anyhow!("Log in to AO3 in Settings first."))?;
    let body = String::from_utf8_lossy(&get(&agent(), url, Some(cookie))?).into_owned();
    if !body.contains("class=\"logged-in\"") {
        bail!("Your AO3 log-in has expired. Log in again in Settings.");
    }
    Ok(body)
}

/// The works on a subscriptions page (`?type=works`): only their link, title and creators.
fn subscribed_works(body: &str) -> SearchPage {
    let (items, has_more) = parse_subscriptions(body);
    let works = items
        .into_iter()
        .filter_map(|(link, title, author)| {
            let Ok(Site::Otw(_, id)) = detect(&format!("{}{link}", AO3.home)) else { return None };
            Some(StoryInfo { url: format!("{}/works/{id}", AO3.home), site: AO3.name.into(), title, author, subscribed: Some(true), ..Default::default() })
        })
        .collect();
    SearchPage { works, has_more, ..Default::default() }
}

/// The series and authors on a subscriptions page, as lists.
fn subscribed_lists(body: &str) -> (Vec<ListSummary>, bool) {
    let (items, more) = parse_subscriptions(body);
    let lists = items
        .into_iter()
        .filter_map(|(link, name, by)| {
            let list = ListRef::parse(&format!("{}{link}", AO3.home))?;
            Some(ListSummary { list, owner: if by.is_empty() { name.clone() } else { by }, name, works: 0 })
        })
        .collect();
    (lists, more)
}

/// The user's subscriptions page: each one's link, name and creators, and whether more pages follow.
fn parse_subscriptions(page: &str) -> (Vec<(String, String, String)>, bool) {
    use scraper::{ElementRef, Html, Selector};
    let doc = Html::parse_document(page);
    let sel = |s: &str| Selector::parse(s).unwrap();
    let clean = |e: ElementRef| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let found = doc
        .select(&sel("dl.subscription dt"))
        .filter_map(|dt| {
            // The first link is the work, series or user; deleted and unrevealed ones have none.
            let link = dt.select(&sel("a")).next()?;
            let by = dt.select(&sel("a[rel=author]")).map(clean).collect::<Vec<_>>().join(", ");
            Some((link.value().attr("href")?.to_string(), clean(link), by))
        })
        .collect();
    (found, doc.select(&sel("a[rel=next], li.next a")).next().is_some())
}

/// An AO3 user's pages that list series, collections or authors, for `user_lists`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserLists {
    /// Series they made.
    Series,
    /// Collections they own or help run.
    Collections,
    /// Series and authors the logged-in user subscribes to (their own account only).
    SubscribedSeries,
    SubscribedAuthors,
}

/// One page (1-based, 20 a page) of a user's series or collections, or of the series or authors
/// the logged-in user subscribes to, and whether more follow. Subscriptions are always asked fresh
/// and don't count works (`works` is 0); subscribed authors are `ListRef::Author` lists.
pub fn user_lists(user: &str, kind: UserLists, page_no: u32, ao3_cookie: Option<&str>) -> Result<(Vec<ListSummary>, bool)> {
    let n = page_no.max(1);
    let home = format!("{}/users/{}", AO3.home, encode(user_of(user)));
    let (url, blurb, prefix) = match kind {
        UserLists::Series => (format!("{}{}/series?page={n}", AO3.home, ao3_user_path(user)), "li.series.blurb", "/series/"),
        UserLists::Collections => (format!("{home}/collections?page={n}"), "li.collection.blurb", "/collections/"),
        UserLists::SubscribedSeries | UserLists::SubscribedAuthors => {
            let what = if kind == UserLists::SubscribedSeries { "series" } else { "users" };
            return Ok(subscribed_lists(&mine(&format!("{home}/subscriptions?type={what}&page={n}"), ao3_cookie)?));
        }
    };
    Ok(parse_list_blurbs(&page(&url, ao3_cookie, "</html>")?, blurb, prefix))
}

/// What an AO3 author's profile says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuthorProfile {
    /// Their AO3 user name (a pseud, "Pseud (user)", belongs to `user`).
    pub user: String,
    /// The profile's own title; empty if none.
    pub title: String,
    /// Plain text, paragraphs separated by blank lines; empty if none.
    pub bio: String,
    /// Whether the logged-in user subscribes to them; None when logged out.
    pub subscribed: Option<bool>,
}

/// An AO3 author's profile (a pseud's is its user's). `author` is a name as a work shows it. Their
/// works and public bookmarks are the lists `ListRef::Author(author)` and `ListRef::Bookmarks(author)`.
pub fn author_profile(author: &str, ao3_cookie: Option<&str>) -> Result<AuthorProfile> {
    let user = user_of(author);
    if user.is_empty() || user == "Anonymous" {
        bail!("This work has no author page.");
    }
    Ok(parse_profile(&page(&format!("{}/users/{}/profile", AO3.home, encode(user)), ao3_cookie, "profile")?, user))
}

fn parse_profile(page: &str, user: &str) -> AuthorProfile {
    use scraper::{ElementRef, Html, Selector};
    let doc = Html::parse_document(page);
    let sel = |s: &str| Selector::parse(s).unwrap();
    let clean = |e: ElementRef| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    AuthorProfile {
        user: user.to_string(),
        title: doc.select(&sel("div.profile > h3.heading:not(.landmark)")).next().map(clean).unwrap_or_default(),
        bio: doc
            .select(&sel("div.bio blockquote.userstuff"))
            .next()
            .map(|q| crate::book::parse_html(&q.inner_html()).into_iter().map(|b| b.text).collect::<Vec<_>>().join("\n\n"))
            .unwrap_or_default(),
        subscribed: subscription_form(&doc).map(|f| f.2),
    }
}

/// A list found by a search or on an author page.
#[derive(Debug, Clone)]
pub struct ListSummary {
    pub list: ListRef,
    pub name: String,
    pub owner: String,
    pub works: u64,
}

/// An AO3 collection search. Empty fields mean any.
#[derive(Debug, Clone, Default)]
pub struct CollectionSearch {
    /// Words in the title.
    pub words: String,
    /// A fandom (or any tag) the collection is about.
    pub fandom: String,
    /// One of `COLLECTION_SORTS`; empty sorts by most works.
    pub sort: String,
    /// "GiftExchange", "PromptMeme" or "no_challenge" (AO3's own values).
    pub challenge: String,
    /// "true" (closed) or "false" (open to new works).
    pub closed: String,
    /// "true" (several fandoms) or "false" (one).
    pub multifandom: String,
}

/// How collections can be ordered: (label, AO3 sort column), all biggest or newest first.
pub const COLLECTION_SORTS: [(&str, &str); 4] = [("Most works", "works_count"), ("Most bookmarks", "bookmarked_items_count"), ("Newest", "created_at"), ("Title", "title.keyword")];
pub const CHALLENGES: [(&str, &str); 4] = [("Any", ""), ("Gift exchange", "GiftExchange"), ("Prompt meme", "PromptMeme"), ("No challenge", "no_challenge")];

/// Enough to fill a screen: one load asks more pages (a pause between them) until it has this many.
const COLLECTIONS_WANTED: usize = 20;
/// ...but asks at most this many pages, so a load never takes long.
const COLLECTION_PAGES: u32 = 4;

/// AO3 collections with works matching `q`, starting at search page `from` (1-based). Collections
/// with no works are left out; when they thin a page out, the next pages are asked too (one at a
/// time, a second apart). Returns the collections and the page to go on from, if any.
pub fn search_collections(q: &CollectionSearch, from: u32, ao3_cookie: Option<&str>) -> Result<(Vec<ListSummary>, Option<u32>)> {
    let mut found = vec![];
    let mut next = Some(from.max(1));
    while let Some(n) = next.filter(|n| *n < from.max(1) + COLLECTION_PAGES && found.len() < COLLECTIONS_WANTED) {
        if n > from.max(1) {
            std::thread::sleep(Duration::from_secs(1));
        }
        let (lists, more) = parse_list_blurbs(&page(&collections_url(q, n), ao3_cookie, "collection")?, "li.collection.blurb", "/collections/");
        found.extend(lists);
        next = more.then_some(n + 1);
    }
    Ok((found, next))
}

fn collections_url(q: &CollectionSearch, page: u32) -> String {
    let sort = if q.sort.is_empty() { "works_count" } else { &q.sort };
    let direction = if sort == "title.keyword" { "asc" } else { "desc" };
    let mut url = format!("{}/collections?page={page}&collection_search%5Bsort_column%5D={sort}&collection_search%5Bsort_direction%5D={direction}", AO3.home);
    for (key, val) in [("title", &q.words), ("tag", &q.fandom), ("challenge_type", &q.challenge), ("closed", &q.closed), ("multifandom", &q.multifandom)] {
        if !val.trim().is_empty() {
            url += &format!("&collection_search%5B{key}%5D={}", encode(val));
        }
    }
    url
}

/// An author's own lists: AO3 series, or Wattpad reading lists (the first 50).
pub fn author_lists(site: SearchSite, author: &str, ao3_cookie: Option<&str>) -> Result<Vec<ListSummary>> {
    let url = author_works_url(site, author, 1).ok_or_else(|| anyhow!("This work has no author page."))?;
    Ok(match site {
        SearchSite::Ao3 => {
            let url = url.replacen("/works?", "/series?", 1);
            parse_list_blurbs(&page(&url, ao3_cookie, "</html>")?, "li.series.blurb", "/series/").0
        }
        SearchSite::Wattpad => {
            let url = format!("https://www.wattpad.com/api/v3/users/{}/lists?limit=50&fields=lists(id,name,numStories,user(name))", encode(author));
            let json: serde_json::Value = serde_json::from_str(&page(&url, None, "\"lists\"")?)?;
            json["lists"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| {
                    Some(ListSummary {
                        list: ListRef::Wattpad(l["id"].as_u64()?),
                        name: l["name"].as_str().unwrap_or("").trim().to_string(),
                        owner: l["user"]["name"].as_str().unwrap_or(author).to_string(),
                        works: l["numStories"].as_u64().unwrap_or(0),
                    })
                })
                .filter(|l| l.works > 0)
                .collect()
        }
    })
}

/// AO3 collection or series blurbs: name (its first link under `prefix`), owner and works count.
fn parse_list_blurbs(page: &str, blurb: &str, prefix: &str) -> (Vec<ListSummary>, bool) {
    use scraper::{ElementRef, Html, Selector};
    let doc = Html::parse_document(page);
    let sel = |s: &str| Selector::parse(s).unwrap();
    let clean = |e: ElementRef| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let found = doc
        .select(&sel(blurb))
        .filter_map(|b| {
            let link = b.select(&sel(&format!("h4.heading a[href^='{prefix}']"))).next()?;
            let list = ListRef::parse(&format!("{}{}", AO3.home, link.value().attr("href")?))?;
            let owner = b.select(&sel("h4.heading a.owner, h4.heading a[rel=author]")).map(clean).collect::<Vec<_>>().join(", ");
            let works = b.select(&sel("dd.works")).next().map(clean).and_then(|n| n.replace(',', "").parse().ok()).unwrap_or(0);
            Some(ListSummary { list, name: clean(link), owner, works })
        })
        .filter(|l| l.works > 0)
        .collect();
    (found, doc.select(&sel("a[rel=next], li.next a")).next().is_some())
}

/// The address of the tag's own page of works when the search is a single tag and nothing else
/// (its default order, newest update first, is the same as "Updated").
fn ao3_tag_page(q: &Search, page: u32) -> Option<String> {
    let tags: Vec<&str> = [ao3_fandoms(q), &q.relationship, &q.characters, &q.tags].into_iter().flat_map(|f| f.split(',')).map(str::trim).filter(|t| !t.is_empty()).collect();
    let typed = [&q.words, &q.title, &q.creators].iter().any(|f| !f.trim().is_empty());
    let plain = !typed && !q.filtered() && matches!(q.sort.as_str(), "" | "_score" | "revised_at") && matches!(q.sort_direction.as_str(), "" | "desc");
    let [tag] = tags[..] else { return None };
    // AO3's own escaping of tag names in addresses.
    let name = tag.replace('/', "*s*").replace('&', "*a*").replace('.', "*d*").replace('?', "*q*").replace('#', "*h*");
    plain.then(|| format!("{}/tags/{}/works?view_adult=true&page={}", AO3.home, encode(&name), page.max(1)))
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

/// The fandoms AO3 is given: none once a relationship or character is picked, since those tags
/// already belong to their fandom and a fandom filter on top drops works filed under its related
/// tags: Naruto + Hatake Kakashi/Umino Iruka found 5,476 where the ship has 7,752 (and AO3's own
/// Naruto page counts 7,747).
fn ao3_fandoms(q: &Search) -> &str {
    if q.relationship.trim().is_empty() && q.characters.trim().is_empty() { &q.fandom } else { "" }
}

fn otw_search_url(site: &Otw, q: &Search, page: u32) -> String {
    let mut url = format!("{}/works/search?view_adult=true&page={}", site.home, page.max(1));
    let rating = AO3_RATINGS.iter().position(|r| *r == q.rating).map_or("", |i| site.ratings[i]);
    let sort = if q.sort.is_empty() { "_score" } else { &q.sort };
    // Ranges AO3 wouldn't read go as typed: better ignored by AO3 than silently dropped here.
    let range = |v: &str| number_range(v).unwrap_or_else(|| v.to_string());
    for (key, val) in [
        ("query", q.words.clone()),
        ("title", q.title.clone()),
        ("creators", q.creators.clone()),
        ("revised_at", date_range(&q.updated).unwrap_or_else(|| q.updated.clone())),
        ("fandom_names", ao3_fandoms(q).to_string()),
        ("relationship_names", q.relationship.clone()),
        ("character_names", q.characters.clone()),
        ("other_tag_names", q.tags.clone()),
        ("rating_ids", rating.to_string()),
        ("excluded_tag_names", q.exclude.clone()),
        ("language_id", q.language.clone()),
        ("word_count", range(&q.length)),
        ("hits", range(&q.hits)),
        ("kudos_count", range(&q.kudos)),
        ("comments_count", range(&q.comments)),
        ("bookmarks_count", range(&q.bookmarks)),
        ("crossover", q.crossover.clone()),
        ("complete", q.complete.clone()),
        ("single_chapter", if q.single_chapter { "1" } else { "" }.to_string()),
        ("sort_column", sort.to_string()),
        ("sort_direction", q.sort_direction.clone()),
    ] {
        if !val.trim().is_empty() {
            url += &format!("&work_search%5B{key}%5D={}", encode(&val));
        }
    }
    // AO3's ids (the only site searched): SquidgeWorld numbers its tags differently.
    for (key, ids) in [("archive_warning_ids", &q.warnings), ("category_ids", &q.categories)] {
        for id in ids.iter().filter(|id| !id.trim().is_empty()) {
            url += &format!("&work_search%5B{key}%5D%5B%5D={}", encode(id));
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
        // Bookmark pages wrap works in their own blurbs; bookmarked series have no /works/ link and drop out.
        .select(&sel("li.work.blurb, li.bookmark.blurb"))
        .filter_map(|w| {
            let one = |s: &str| w.select(&sel(s)).next().map(clean).unwrap_or_default();
            let all = |s: &str| w.select(&sel(s)).map(clean).collect::<Vec<_>>();
            // "/works/123", or "/collections/<name>/works/123" inside a collection.
            let link = w.select(&sel("h4.heading a[href*='/works/']")).next()?;
            let id = link.value().attr("href")?.rsplit("/works/").next()?.split(|c: char| !c.is_ascii_digit()).next().filter(|d| !d.is_empty())?.to_string();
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
                likes: one("dd.kudos").replace(',', "").parse().unwrap_or(0),
                reads: one("dd.hits").replace(',', "").parse().unwrap_or(0),
                updated: iso_date(&one("p.datetime")),
                status: status_of(&chapters).into(),
                chapters,
                language: one("dd.language"),
                warnings: all("li.warnings a.tag"),
                category: w.select(&sel("span.category")).next().and_then(|e| e.value().attr("title")).filter(|t| !t.starts_with("No ")).unwrap_or("").into(),
                comments: one("dd.comments").replace(',', "").parse().unwrap_or(0),
                bookmarks: one("dd.bookmarks").replace(',', "").parse().unwrap_or(0),
                // History blurbs say "(Marked for Later.)"; bookmark blurbs are the user's own, or offer "Save" or "Saved".
                marked_for_later: w.select(&sel("h4.viewed")).next().map(|h| clean(h).contains("(Marked for Later.)")),
                bookmarked: if w.select(&sel("div.own.user.module")).next().is_some() {
                    Some(true)
                } else {
                    w.select(&sel("ul.actions a")).map(clean).find_map(|a| match a.as_str() {
                        "Saved" => Some(true),
                        "Save" => Some(false),
                        _ => None,
                    })
                },
                ..Default::default()
            })
        })
        .collect();
    // "52,232 Found" on searches, "1 - 20 of 78,244 Works in …" on tag and author pages, just
    // "8 Works by …" when they fit on one page.
    let count = |h: &str| -> Option<u64> { h.split_whitespace().next()?.replace(',', "").parse().ok() };
    let total = doc
        .select(&sel("h3.heading"))
        .map(clean)
        .find(|h| h.contains("Found"))
        .and_then(|h| count(&h))
        .or_else(|| doc.select(&sel("h2.heading")).map(clean).find(|h| h.contains(" Works ") || h.contains(" Bookmarks ")).and_then(|h| count(h.split_once(" of ").map_or(h.as_str(), |x| x.1))))
        // A series page: "Works: 3" in the series' own stats.
        .or_else(|| doc.select(&sel("dl.series.meta dl.stats dd.works, dl.stats dd.works")).next().and_then(|d| clean(d).replace(',', "").parse().ok()))
        .unwrap_or(0);
    // Searches mark the link rel="next", tag pages only by its list item.
    SearchPage { works, total, has_more: doc.select(&sel("a[rel=next], li.next a")).next().is_some(), hidden: 0 }
}

fn wattpad_search_url(q: &Search, page: u32) -> String {
    let language = LANGUAGES.iter().find(|l| l.1 == q.language).map_or(String::new(), |l| format!("&language={}", l.2));
    format!(
        "https://www.wattpad.com/v4/search/stories?query={}&mature=1{}{language}&limit=20&offset={}&fields=stories({WATTPAD_FIELDS}),total,nextUrl",
        encode(&wattpad_words(q, true)),
        if q.complete == "T" { "&filter=complete" } else { "" },
        (page.max(1) - 1) * 20
    )
}

fn parse_wattpad_search(json: &str) -> Result<SearchPage> {
    let json: serde_json::Value = serde_json::from_str(json)?;
    let works = json["stories"]
        .as_array()
        .into_iter()
        .flatten()
        // Paid stories can't be downloaded whole.
        .filter(|s| s["isPaywalled"] != true)
        .map(wattpad_info)
        .collect();
    Ok(SearchPage { works, total: json["total"].as_u64().unwrap_or(0), has_more: json["nextUrl"].is_string(), hidden: 0 })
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
        ..Default::default()
    })
}

/// Pages `page` keeps: cookie and address, when, body.
static RECENT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(Vec::new());

/// Drops pages asked with an AO3 log-in (keys without one start with a space), after an action
/// changed what they show (a Subscribe button).
fn forget_logged_in() {
    RECENT.lock().unwrap().retain(|(key, ..)| key.starts_with(' '));
}

/// GET a page that must contain `marker` (anything else is an error or login page). Pages are
/// kept for 10 minutes, so repeating a search or saving a story just looked up is instant.
/// The cookie only ever goes to AO3.
fn page(url: &str, ao3_cookie: Option<&str>, marker: &str) -> Result<String> {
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
    fn comments_and_kudos_errors() {
        // Trimmed from a real AO3 comment page: a user, a guest, a deleted account, a reply (left out).
        let page = r##"<div id="main"><div id="comments_placeholder"><ol class="pagination"><li class="next"><a href="?page=2">Next</a></li></ol><ol class="thread">
<li class="odd comment group" id="comment_1"><h4 class="heading byline"><a href="/users/Ann/pseuds/Ann">Ann</a><span class='parent'> on <a href="/works/1/chapters/9">Chapter 1</a></span>
<span class="posted datetime"><abbr class="day">Thu</abbr> <span class="date">15</span> <abbr class="month">Nov</abbr> <span class="year">2018</span></span></h4>
<blockquote class="userstuff"><p>Loved it.</p><p>More!</p></blockquote></li>
<li><ol class="thread"><li class="comment" id="comment_9"><h4 class="byline"><a href="/users/Author">Author</a></h4><blockquote class="userstuff"><p>Thanks</p></blockquote></li></ol></li>
<li class="even guest comment group" id="comment_2"><h4 class="heading byline"><span>Val</span><span class="role"> (Guest)</span><span class='parent'> on <a href="/works/1/chapters/9">Chapter 2</a></span></h4><blockquote class="userstuff"><p>Hi</p></blockquote></li>
<li class="odd comment group" id="comment_3"><h4 class="heading byline">
  Account Deleted
  <span class='parent'> on <a href="#">Chapter 3</a></span></h4><blockquote class="userstuff"><p>Old</p></blockquote></li>
</ol></div></div>"##;
        let (comments, more) = parse_comments(page);
        assert!(more);
        assert_eq!(comments.iter().map(|c| c.author.as_str()).collect::<Vec<_>>(), ["Ann", "Val", "Account Deleted"]);
        assert_eq!(comments[0], Comment { author: "Ann".into(), chapter: "Chapter 1".into(), date: "15 Nov 2018".into(), text: "Loved it.\n\nMore!".into() });
        assert_eq!(kudos_errors(r#"{"errors":{"ip_address":["^You have already left kudos here. :)"]}}"#), ["You have already left kudos here. :)"]);
        assert_eq!(kudos_errors(r#"{"errors":["^You can't leave kudos on your own work."]}"#), ["You can't leave kudos on your own work."]);
        assert!(kudos_errors("<html>").is_empty());
    }

    #[test]
    fn chapter_ids_and_pseuds() {
        let nav = scraper::Html::parse_document(r#"<ol class="chapter index group"><li><a href="/works/9/chapters/11">1. A</a></li><li><a href="/works/9/chapters/12">2. B</a></li></ol>"#);
        assert_eq!(chapter_ids(&nav), [11, 12]);
        let one = scraper::Html::parse_document(r#"<form><input type="hidden" name="comment[pseud_id]" value="5"></form>"#);
        assert_eq!(pseud_in(&one, "comment[pseud_id]").as_deref(), Some("5"));
        let many = scraper::Html::parse_document(r#"<select name="bookmark[pseud_id]"><option value="1">a</option><option selected value="2">b</option></select>"#);
        assert_eq!(pseud_in(&many, "bookmark[pseud_id]").as_deref(), Some("2"));
        assert!(ao3_work_id("https://squidgeworld.org/works/3").is_err());
        assert_eq!(ao3_work_id("https://archiveofourown.org/works/3/chapters/4").unwrap(), 3);
    }

    #[test]
    fn links_in_the_search_box() {
        assert_eq!(as_link(" https://archiveofourown.org/works/1 ").unwrap(), "https://archiveofourown.org/works/1");
        assert_eq!(as_link("www.wattpad.com/story/7-x").unwrap(), "https://www.wattpad.com/story/7-x");
        assert_eq!(as_link("fanfiction.net/s/5782108/1/").unwrap(), "https://fanfiction.net/s/5782108/1/");
        for words in ["time travel", "Kakashi/Iruka", "", "slow-burn", "Mr. Robot/Elliot", "1/2"] {
            assert_eq!(as_link(words), None, "{words}");
        }
    }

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
              <dt>Categories:</dt><dd><a>F/M</a>, <a>M/M</a></dd>
              <dt>Language:</dt><dd>English</dd>
              <dt>Fandoms:</dt><dd><a>Naruto</a>, <a>Boruto</a></dd>
              <dt>Relationship:</dt><dd><a>Hatake Kakashi/Umino Iruka</a></dd>
              <dt>Characters:</dt><dd><a>Hatake Kakashi</a></dd>
              <dt>Additional Tags:</dt><dd><a>Fluff</a>, <a>Slow Burn</a></dd>
              <dt>Stats:</dt><dd> Published: 2019-03-17
                Words: 12,345
                Chapters: 3/? Comments: 7 </dd></dl>
            <h1>My Fic</h1><div class="byline">by <a rel="author" href="/users/a">Author A</a></div>
            <p>Summary</p><blockquote class="userstuff"><p>First line.</p><p>Second line.</p></blockquote>
            <p>Notes</p><blockquote class="userstuff"><p>Thanks!</p></blockquote></div></div>
            <div id="chapters"><h2>Chapter 1</h2><p>Hi.</p></div></body></html>"#;
        let i = parse_otw_story(page);
        assert_eq!((i.title.as_str(), i.author.as_str()), ("My Fic", "Author A"));
        assert_eq!(i.rating, "Teen And Up Audiences");
        assert_eq!(i.warnings, ["No Archive Warnings Apply"]);
        assert_eq!((i.category.as_str(), i.language.as_str(), i.comments), ("F/M, M/M", "English", 7));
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
        let story = |extra: &str| format!(r#"{{"id":"7","title":"Ninja & Co","user":{{"name":"ann"}},"description":"Hi.\n \n\nVote!","completed":true,"numParts":2,"length":600,"tags":["naruto"],"voteCount":12,"readCount":3400,"lastPublishedPart":{{"createDate":"2024-04-10 16:00:30"}}{extra}}}"#);
        let json = format!(r#"{{"total":3,"nextUrl":"x","stories":[{},{},{}]}}"#, story(r#","mature":false"#), story(r#","mature":true"#), story(r#","isPaywalled":true"#));
        let r = parse_wattpad_search(&json).unwrap();
        assert_eq!((r.total, r.has_more, r.works.len()), (3, true, 2), "paid stories left out");
        // Wattpad only knows mature or not: a rating keeps one side.
        let keeps = |rating: &str| r.works.iter().filter(|w| Search { rating: rating.into(), ..Default::default() }.keeps(w, true)).count();
        assert_eq!((keeps(""), keeps("Teen"), keeps("Explicit")), (2, 1, 1));
        let w = &r.works[1];
        assert_eq!(w.summary, "Hi.\n\nVote!");
        assert_eq!((w.url.as_str(), w.rating.as_str(), w.status.as_str()), ("https://www.wattpad.com/story/7", "Mature", "Complete"));
        assert_eq!(w.facts(), ["12 votes", "3.4k reads", "Updated 2024-04-10"]);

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
        for site in SearchSite::ALL {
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
    fn collection_search_urls() {
        let q = CollectionSearch { words: "naruto fics".into(), challenge: "PromptMeme".into(), ..Default::default() };
        let url = collections_url(&q, 2);
        assert!(url.starts_with("https://archiveofourown.org/collections?page=2&collection_search%5Bsort_column%5D=works_count&collection_search%5Bsort_direction%5D=desc"), "{url}");
        assert!(url.contains("&collection_search%5Btitle%5D=naruto%20fics") && url.contains("&collection_search%5Bchallenge_type%5D=PromptMeme") && !url.contains("closed"));
        assert!(collections_url(&CollectionSearch { sort: "title.keyword".into(), ..Default::default() }, 1).contains("sort_direction%5D=asc"));
    }

    #[test]
    fn list_links() {
        assert_eq!(ListRef::parse("https://archiveofourown.org/collections/yuletide/works?page=2"), Some(ListRef::Collection("yuletide".into())));
        assert_eq!(ListRef::parse("archiveofourown.org/series/1996009"), Some(ListRef::Series(1996009)));
        assert_eq!(ListRef::parse("https://archiveofourown.org/users/GingerAnn/pseuds/Ginger/bookmarks"), Some(ListRef::Bookmarks("Ginger (GingerAnn)".into())));
        assert_eq!(ListRef::parse("https://archiveofourown.org/users/GingerAnn/bookmarks?page=3"), Some(ListRef::Bookmarks("GingerAnn".into())));
        assert_eq!(ListRef::parse("https://www.wattpad.com/list/1869525651-beyond-the-ordinary"), Some(ListRef::Wattpad(1869525651)));
        assert_eq!(ListRef::parse("https://archiveofourown.org/works/16549325"), None);
        assert_eq!(ListRef::parse("https://www.wattpad.com/story/81573543-text-me"), None);
        assert_eq!(ListRef::Series(7).url(), "https://archiveofourown.org/series/7");
        // A series page counts its works in its own stats; bookmarked series are skipped.
        let series = r#"<h2 class="heading">My series</h2><dl class="series meta group"><dd><dl class="stats"><dt class="works">Works:</dt><dd class="works">3</dd></dl></dd></dl>"#;
        assert_eq!(parse_otw_search(&AO3, series).total, 3);
        let marks = r#"<h2 class="heading">1 - 20 of 75 Bookmarks by x</h2>
            <li class="bookmark blurb group"><h4 class="heading"><a href="/series/4">A series</a></h4></li>
            <li class="bookmark blurb group"><h4 class="heading"><a href="/works/9">A work</a> by <a rel="author" href="/users/y">y</a></h4></li>"#;
        let found = parse_otw_search(&AO3, marks);
        assert_eq!((found.total, found.works.len(), found.works[0].title.as_str()), (75, 1, "A work"));
        let coll = r#"<h2 class="heading">1 - 20 of 42,935 Works in Yuletide</h2>
            <li class="work blurb group"><h4 class="heading"><a href="/collections/yuletide/works/77">Gift</a></h4></li>"#;
        let found = parse_otw_search(&AO3, coll);
        assert_eq!((found.total, found.works[0].url.as_str()), (42935, "https://archiveofourown.org/works/77"));
        let blurbs = r#"<li class="collection picture blurb group"><h4 class="heading"><a href="/collections/naruto_fics">Naruto Fics</a>
            <span class="name">(naruto_fics)</span> by <a class="owner" href="/users/o">o</a></h4><dl class="stats"><dd class="works"><a>1,204</a></dd></dl></li>
            <li class="collection picture blurb group"><h4 class="heading"><a href="/collections/empty">Empty</a></h4><dl class="stats"><dd class="works"><a>0</a></dd></dl></li>"#;
        let (lists, _) = parse_list_blurbs(blurbs, "li.collection.blurb", "/collections/");
        assert_eq!(lists.len(), 1);
        assert_eq!((&lists[0].list, lists[0].name.as_str(), lists[0].owner.as_str(), lists[0].works), (&ListRef::Collection("naruto_fics".into()), "Naruto Fics", "o", 1204));
    }

    /// Lists on each site, live: `cargo test -p fander-core live_lists -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_lists() {
        for list in [ListRef::Wattpad(1869525651), ListRef::Series(1996009), ListRef::Bookmarks("GingerAnn".into())] {
            let t = Instant::now();
            let p = list_works(&list, 1, None, None).unwrap();
            println!("{list:?}: \"{}\" by {}: {} of {} in {:?}, more: {}", p.name, p.owner, p.page.works.len(), p.page.total, t.elapsed(), p.page.has_more);
            assert!(!p.page.works.is_empty() && !p.name.is_empty());
        }
        let q = CollectionSearch { words: "naruto".into(), ..Default::default() };
        let t = Instant::now();
        let (found, next) = search_collections(&q, 1, None).unwrap();
        println!("collections: {} in {:?} (next page: {next:?}), first: {:?}", found.len(), t.elapsed(), found.first());
        let q = CollectionSearch { fandom: "Naruto".into(), challenge: "GiftExchange".into(), ..Default::default() };
        let (gifts, _) = search_collections(&q, 1, None).unwrap();
        println!("Naruto gift exchanges: {}, first: {:?}", gifts.len(), gifts.first());
        let first = found.first().unwrap().list.clone();
        let p = list_works(&first, 1, None, None).unwrap();
        println!("{first:?}: \"{}\": {} of {}", p.name, p.page.works.len(), p.page.total);
        println!("series by GingerAnn: {:?}", author_lists(SearchSite::Ao3, "GingerAnn", None).unwrap());
        println!("lists by wattpad: {}", author_lists(SearchSite::Wattpad, "wattpad", None).unwrap().len());
    }

    #[test]
    fn author_pages() {
        let url = |site, a| author_works_url(site, a, 2);
        assert_eq!(url(SearchSite::Ao3, "Stand_of_Fish").unwrap(), "https://archiveofourown.org/users/Stand_of_Fish/works?page=2");
        assert_eq!(url(SearchSite::Ao3, "Fishy Pen (Stand_of_Fish)").unwrap(), "https://archiveofourown.org/users/Stand_of_Fish/pseuds/Fishy%20Pen/works?page=2");
        assert_eq!(url(SearchSite::Ao3, "Anonymous"), None);
        assert_eq!(url(SearchSite::Ao3, " "), None);
        assert!(url(SearchSite::Wattpad, "Mendokusai_xxx").unwrap().starts_with("https://www.wattpad.com/api/v3/users/Mendokusai_xxx/stories?offset=20&limit=20&"));
        // One page of works: the heading has no "of".
        let page = r#"<h2 class="heading">8 Works by <a href="/users/x">x</a></h2><ol class="work index group"></ol>"#;
        assert_eq!(parse_otw_search(&AO3, page).total, 8);
        let page = r#"<h2 class="heading">1 - 20 of 45 Works by <a href="/users/x">x</a></h2>"#;
        assert_eq!(parse_otw_search(&AO3, page).total, 45);
    }

    /// An author's works on each site, live: `cargo test -p fander-core live_author -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_author() {
        for (site, author) in [(SearchSite::Wattpad, "Mendokusai_xxx"), (SearchSite::Ao3, "Stand_of_Fish")] {
            let t = Instant::now();
            let r = author_works(site, author, 1, None).unwrap();
            println!("{}: {} of {} in {:?}, more: {}", site.name(), r.works.len(), r.total, t.elapsed(), r.has_more);
            assert!(!r.works.is_empty() && r.total >= r.works.len() as u64);
            assert!(r.works.iter().all(|w| w.author.contains(author)));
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
        for (tag, name) in [
            ("Naruto", "Naruto"),
            ("Naruto (Anime & Manga)", "Naruto"),
            ("ハイスクール DxD - 石踏 一榮 | High School DxD - Ishibumi Ichiei", "High School DxD"),
            ("Fate/stay night & Related Fandoms", "Fate/stay night & Related Fandoms"),
            ("(untitled)", "(untitled)"),
        ] {
            assert_eq!(fandom_name(tag), name);
        }
        let q = Search {
            words: "time - travel".into(),
            fandom: "Harry Potter - J. K. Rowling".into(),
            relationship: "Draco Malfoy/Harry Potter, Hermione Granger & Ron Weasley, Hatake Kakashi/Original Female Character(s)".into(),
            ..Default::default()
        };
        // The user's own words stay as typed; one name per person, each word once.
        assert_eq!(wattpad_words(&q, false), "time - travel Harry Potter Draco Hermione Ron Hatake");
        assert!(!q.is_empty() && Search::default().is_empty());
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

    /// A ship on both sites, live: `cargo test -p fander-core live_ship -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_ship() {
        let q = Search { relationship: "Hatake Kakashi/Umino Iruka".into(), ..Default::default() };
        let t = Instant::now();
        let w = search(SearchSite::Wattpad, &q, 1, None).unwrap();
        println!("Wattpad: {} as {:?} in {:?}", w.total, wattpad_words(&q, false), t.elapsed());
        assert!(w.total > 500, "first names find far more than full names (122)");
        let t = Instant::now();
        let a = search(SearchSite::Ao3, &q, 1, None).unwrap();
        println!("AO3 tag page: {} in {:?}, first: {} ({:?})", a.total, t.elapsed(), a.works[0].title, a.works[0].facts());
        assert!(a.total > 5000 && a.has_more && a.works[0].reads > 0);
    }

    #[test]
    fn ao3_log_in_pages() {
        let form = r#"<html><head><meta name="csrf-token" content="meta" /></head><body>
          <form id="new_user_session_small" action="/users/login" method="post"><input type="hidden" name="authenticity_token" value="small" /></form>
          <form class="new_user" id="new_user" action="/users/login" method="post"><input type="hidden" name="authenticity_token" value="tok123" autocomplete="off" />
          <input type="text" name="user[login]" id="user_login" /></form></body></html>"#;
        assert_eq!(login_token(form).unwrap(), "tok123");
        assert!(login_token("<html></html>").is_none());
        let home = r#"<html><body class="logged-in"><ul id="greeting"><li class="dropdown"><a class="dropdown-toggle" href="/users/Kaka_Fan/pseuds/Kaka_Fan">Hi, Kaka_Fan!</a></li>
          <li><a href="/users/Kaka_Fan/inbox">Inbox</a></li></ul></body></html>"#;
        assert_eq!(logged_in_as(home).unwrap(), "Kaka_Fan");
        let wrong = r#"<html><body class="logged-out"><div class="flash error">The password or user name you entered doesn't match our records.</div></body></html>"#;
        assert_eq!(logged_in_as(wrong).unwrap_err().to_string(), "The password or user name you entered doesn't match our records.");
        assert!(logged_in_as("<html><body></body></html>").unwrap_err().to_string().contains("didn't log you in"));
        // Logged out, the page links to /users/login, which is no user.
        assert!(logged_in_as(r#"<html><body class="logged-out"><div id="login"><a id="login-dropdown" href="/users/login">Log In</a></div></body></html>"#).is_err());
    }

    #[test]
    fn filters_sites_cant_apply() {
        let w = StoryInfo { title: "Ninja Days".into(), author: "Ann, Bo".into(), summary: "A tale of MPREG and more.".into(), tags: vec!["naruto".into(), "majorcharacterdeath".into()], words: 30_000, ..Default::default() };
        let q = |f: fn(&mut Search)| {
            let mut q = Search::default();
            f(&mut q);
            q
        };
        assert!(q(|_| {}).keeps(&w, true));
        assert!(!q(|q| q.hide_authors = "zed, bo".into()).keeps(&w, false), "any co-author, any case");
        assert!(q(|q| q.hide_authors = "B".into()).keeps(&w, false), "whole names only");
        assert!(!q(|q| q.hide_words = "mpreg".into()).keeps(&w, false));
        assert!(!q(|q| q.exclude = "Major Character Death".into()).keeps(&w, true));
        assert!(q(|q| q.exclude = "Major Character Death".into()).keeps(&w, false), "AO3 leaves tags out itself");
        assert!(q(|q| q.length = "10000-50000".into()).keeps(&w, true));
        assert!(!q(|q| q.length = "<10000".into()).keeps(&w, true));
        assert!(!q(|q| q.length = ">100000".into()).keeps(&w, true));
        let url = otw_search_url(&AO3, &q(|q| {
            q.tags = "Fluff".into();
            q.exclude = "Major Character Death".into();
            q.language = "es".into();
            q.length = "10000-50000".into();
            q.crossover = "F".into();
        }), 1);
        for part in ["excluded_tag_names%5D=Major%20Character%20Death", "language_id%5D=es", "word_count%5D=10000-50000", "crossover%5D=F"] {
            assert!(url.contains(part), "{part}");
        }
        assert!(wattpad_search_url(&q(|q| q.language = "es".into()), 1).contains("&language=5&"));
        assert!(!wattpad_search_url(&q(|_| {}), 1).contains("language="));
        assert!(ao3_tag_page(&q(|q| { q.fandom = "Naruto".into(); q.language = "es".into() }), 1).is_none());
        assert!(suggest_url(TagKind::Any, "Naruto").ends_with("/autocomplete/tag?term="));
    }

    #[test]
    fn every_ao3_filter_in_the_url() {
        let q = Search {
            title: "Red Thread".into(),
            creators: "Ann, Bo".into(),
            updated: "<2 Weeks ago".into(),
            rating: "Not Rated".into(),
            complete: "F".into(),
            single_chapter: true,
            warnings: vec!["16".into(), "18".into()],
            categories: vec!["23".into()],
            length: "1,000 - 5,000".into(),
            hits: "1000+".into(),
            kudos: "> 100".into(),
            comments: "<5".into(),
            bookmarks: "10k".into(),
            language: "fi".into(),
            sort: "comments_count".into(),
            sort_direction: "asc".into(),
            ..Default::default()
        };
        let url = otw_search_url(&AO3, &q, 1);
        for part in [
            "work_search%5Btitle%5D=Red%20Thread",
            "work_search%5Bcreators%5D=Ann%2C%20Bo",
            "work_search%5Brevised_at%5D=%3C2%20weeks",
            "work_search%5Brating_ids%5D=9",
            "work_search%5Bcomplete%5D=F",
            "work_search%5Bsingle_chapter%5D=1",
            "work_search%5Barchive_warning_ids%5D%5B%5D=16&work_search%5Barchive_warning_ids%5D%5B%5D=18",
            "work_search%5Bcategory_ids%5D%5B%5D=23",
            "work_search%5Bword_count%5D=1000-5000",
            "work_search%5Bhits%5D=%3E999",
            "work_search%5Bkudos_count%5D=%3E100",
            "work_search%5Bcomments_count%5D=%3C5",
            "work_search%5Bbookmarks_count%5D=10000",
            "work_search%5Blanguage_id%5D=fi",
            "work_search%5Bsort_column%5D=comments_count",
            "work_search%5Bsort_direction%5D=asc",
        ] {
            assert!(url.contains(part), "{part} in {url}");
        }
        // SquidgeWorld has no "Not Rated" id: no rating sent.
        assert!(!otw_search_url(&SQUIDGE, &q, 1).contains("rating_ids"));
        assert!(!otw_search_url(&AO3, &Search { words: "x".into(), ..Default::default() }, 1).contains("single_chapter"));
        assert_eq!(AO3_LANGUAGES.len(), 168);
        assert!(LANGUAGES.iter().all(|l| AO3_LANGUAGES.iter().any(|a| a.1 == l.1)), "Wattpad's languages are AO3 codes");
        assert!(SORTS.iter().all(|s| AO3_SORTS.contains(s) || AO3_SORTS.iter().any(|a| a.1 == s.1)));
    }

    #[test]
    fn tag_page_only_without_filters() {
        let one = Search { fandom: "Naruto".into(), ..Default::default() };
        assert!(ao3_tag_page(&one, 1).is_some());
        assert!(ao3_tag_page(&Search { sort_direction: "desc".into(), ..one.clone() }, 1).is_some(), "desc is the tag page's own order");
        let filtered: [fn(&mut Search); 14] = [
            |q| q.title = "x".into(),
            |q| q.creators = "x".into(),
            |q| q.updated = "<1 week".into(),
            |q| q.complete = "F".into(),
            |q| q.single_chapter = true,
            |q| q.warnings = vec!["16".into()],
            |q| q.categories = vec!["21".into()],
            |q| q.hits = ">10".into(),
            |q| q.kudos = ">10".into(),
            |q| q.comments = ">10".into(),
            |q| q.bookmarks = ">10".into(),
            |q| q.sort_direction = "asc".into(),
            |q| q.sort = "title_to_sort_on".into(),
            |q| q.rating = "Not Rated".into(),
        ];
        for (i, f) in filtered.iter().enumerate() {
            let mut q = one.clone();
            f(&mut q);
            assert!(ao3_tag_page(&q, 1).is_none(), "filter {i}");
        }
    }

    #[test]
    fn ranges_as_people_type_them() {
        for (typed, ao3) in [
            ("", ""),
            ("  ", ""),
            ("1,000-5,000", "1000-5000"),
            ("1000 - 5000", "1000-5000"),
            ("5000-1000", "1000-5000"),
            ("10k–50k", "10000-50000"),
            ("1000+", ">999"),
            (">= 1000", ">999"),
            ("<= 10", "<11"),
            ("> 1000", ">1000"),
            ("<2.5k", "<2500"),
            ("42", "42"),
            ("0+", ""),
        ] {
            assert_eq!(number_range(typed).as_deref(), Some(ao3), "{typed}");
        }
        for typed in ["lots", "1.5", "1e3", "-5", "1000-", ">", "1-2-3", "inf"] {
            assert_eq!(number_range(typed), None, "{typed}");
        }
        for (typed, ao3) in [("", ""), ("< 2 weeks", "<2 weeks"), ("<2 Weeks ago", "<2 weeks"), ("> 1 year ago", ">1 year"), ("1 - 2 years", "1-2 years"), ("3 day", "3 days"), ("ago", "")] {
            assert_eq!(date_range(typed).as_deref(), Some(ao3), "{typed}");
        }
        for typed in ["yesterday", "2 fortnights", "<1-2 years", "weeks", "< x weeks"] {
            assert_eq!(date_range(typed), None, "{typed}");
        }
    }

    #[test]
    fn ao3_only_filters_kept_but_not_sent() {
        let q = Search {
            words: "magic".into(),
            title: "x".into(),
            creators: "y".into(),
            rating: "Not Rated".into(),
            complete: "T".into(),
            single_chapter: true,
            warnings: vec!["16".into()],
            categories: vec!["23".into()],
            sort: "comments_count".into(),
            sort_direction: "asc".into(),
            language: "fi".into(),
            length: ">1000".into(),
            hits: ">1".into(),
            kudos: ">1".into(),
            comments: ">1".into(),
            bookmarks: ">1".into(),
            updated: "<1 week".into(),
            crossover: "F".into(),
            exclude: "Angst".into(),
            hide_words: "mpreg".into(),
            ..Default::default()
        };
        let ao3 = q.for_sites(&[SearchSite::Ao3]);
        assert_eq!(format!("{ao3:?}"), format!("{q:?}"), "AO3 alone gets everything");
        let both = q.for_sites(&SearchSite::ALL);
        let cleared = Search { words: "magic".into(), complete: "T".into(), exclude: "Angst".into(), hide_words: "mpreg".into(), ..Default::default() };
        assert_eq!(format!("{both:?}"), format!("{cleared:?}"));
        // Shared values stay.
        let shared = Search { rating: "Teen".into(), sort: "kudos_count".into(), language: "es".into(), length: "<10000".into(), ..Default::default() };
        assert_eq!(format!("{:?}", shared.for_sites(&[SearchSite::Wattpad])), format!("{shared:?}"));
        // What can run on its own.
        assert!(Search::default().is_empty());
        assert!(Search { hide_words: "x".into(), sort: "hits".into(), ..Default::default() }.is_empty(), "hiding and order alone aren't a search");
        assert!(!Search { title: "Red".into(), ..Default::default() }.is_empty());
        assert!(!Search { creators: "Ann".into(), ..Default::default() }.is_empty());
        assert!(!Search { kudos: ">50000".into(), ..Default::default() }.is_empty(), "AO3 searches on filters alone");
        assert!(!Search { single_chapter: true, ..Default::default() }.is_empty());
        assert_eq!(wattpad_words(&Search { kudos: ">1".into(), ..Default::default() }, false), "", "Wattpad then has nothing to ask");
    }

    #[test]
    fn wattpad_keeps_in_progress_and_typed_lengths() {
        let w = StoryInfo { status: "Complete".into(), words: 3_000, ..Default::default() };
        let q = |complete: &str, length: &str| Search { complete: complete.into(), length: length.into(), ..Default::default() };
        assert!(!q("F", "").keeps(&w, true));
        assert!(q("T", "").keeps(&w, true));
        assert!(q("F", "").keeps(&w, false), "AO3 filters itself");
        assert!(q("", "1,000-5,000").keeps(&w, true));
        assert!(!q("", "5k+").keeps(&w, true));
        assert!(wattpad_search_url(&q("T", ""), 1).contains("&filter=complete"));
        assert!(!wattpad_search_url(&q("F", ""), 1).contains("filter="));
    }

    #[test]
    fn blurbs_with_warnings_language_and_counts() {
        let page = r#"<ol class="work index group"><li id="work_1" class="work blurb group work-1" role="article">
          <div class="header module"><h4 class="heading"><a href="/works/1">Fic</a> by <a rel="author" href="/users/a/pseuds/a">a</a></h4>
            <h5 class="fandoms heading"><span class="landmark">Fandoms:</span> <a class="tag" href="/tags/Naruto/works">Naruto</a> &nbsp;</h5>
            <ul class="required-tags">
              <li><a class="help symbol question modal" title="Symbols key" href="/help/symbols-key.html"><span class="rating-teen rating" title="Teen And Up Audiences"><span class="text">Teen And Up Audiences</span></span></a></li>
              <li><a class="help symbol question modal" href="/help/symbols-key.html"><span class="warning-yes warnings" title="Graphic Depictions Of Violence, Major Character Death"><span class="text">x</span></span></a></li>
              <li><a class="help symbol question modal" href="/help/symbols-key.html"><span class="category-multi category" title="F/M, M/M"><span class="text">F/M, M/M</span></span></a></li>
              <li><a class="help symbol question modal" href="/help/symbols-key.html"><span class="complete-yes iswip" title="Complete Work"><span class="text">Complete Work</span></span></a></li>
            </ul><p class="datetime">03 Feb 2024</p></div>
          <h6 class="landmark heading">Tags</h6><ul class="tags commas">
            <li class='warnings'><strong><a class="tag" href="/tags/a/works">Graphic Depictions Of Violence</a></strong></li> <li class='warnings'><strong><a class="tag" href="/tags/b/works">Major Character Death</a></strong></li>
            <li class='relationships'><a class="tag" href="/tags/c/works">A/B</a></li></ul>
          <dl class="stats"><dt class="language">Language:</dt><dd class="language" lang="es">Español</dd>
            <dt class="words">Words:</dt><dd class="words">1,200</dd><dt class="chapters">Chapters:</dt><dd class="chapters">1/1</dd>
            <dt class="comments">Comments:</dt><dd class="comments"><a href="/works/1?show_comments=true#comments">1,024</a></dd>
            <dt class="kudos">Kudos:</dt><dd class="kudos"><a href="/works/1#kudos">3,456</a></dd>
            <dt class="bookmarks">Bookmarks:</dt><dd class="bookmarks"><a href="/works/1/bookmarks">88</a></dd>
            <dt class="hits">Hits:</dt><dd class="hits">78,901</dd></dl></li>
          <li id="work_2" class="work blurb group" role="article"><div class="header module"><h4 class="heading"><a href="/works/2">Gen fic</a></h4>
            <ul class="required-tags"><li><a><span class="category-none category" title="No category"><span class="text">No category</span></span></a></li></ul></div></li></ol>"#;
        let r = parse_otw_search(&AO3, page);
        let w = &r.works[0];
        assert_eq!((w.language.as_str(), w.category.as_str(), w.comments, w.bookmarks, w.likes), ("Español", "F/M, M/M", 1024, 88, 3456));
        assert_eq!(w.warnings, ["Graphic Depictions Of Violence", "Major Character Death"]);
        assert_eq!(w.tags, ["A/B"], "warnings aren't tags");
        assert_eq!((w.marked_for_later, w.bookmarked, w.subscribed), (None, None, None), "a search says nothing about the user");
        assert_eq!(r.works[1].category, "");
    }

    #[test]
    fn the_users_own_pages() {
        // History (/users/me/readings): one marked for later, one not, one deleted.
        let history = r#"<body class="logged-in"><h2 class="heading">History</h2><ol class="reading work index group">
          <li id="work_5" class="reading work blurb group work-5" role="article"><div class="header module"><h4 class="heading"><a href="/works/5">Later</a> by <a rel="author" href="/users/b/pseuds/b">b</a></h4><p class="datetime">01 Jan 2025</p></div>
            <div class="user module group"><h4 class="viewed heading"><span>Last visited:</span> 20 Dec 2026 (Update available.) Visited 3 times (Marked for Later.)</h4>
            <ul class="actions"><li><form class="ajax-remove" action="/users/me/readings/9?page=1" method="post"><input type="hidden" name="_method" value="delete"><input type="submit" value="Delete from History"></form></li></ul></div></li>
          <li id="work_6" class="reading work blurb group work-6" role="article"><div class="header module"><h4 class="heading"><a href="/works/6">Read</a> by <a rel="author" href="/users/c/pseuds/c">c</a></h4></div>
            <div class="user module group"><h4 class="viewed heading"><span>Last visited:</span> 19 Dec 2026 (Latest version.) Visited once</h4></div></li>
          <li class="deleted reading work blurb group" role="article"><div class="user module group"><h4 class="viewed heading">(Deleted work, last visited 01 Jan 2020)</h4></div></li></ol>
          <nav class="pagy nav"><a href="/users/me/readings?page=2" rel="next">Next</a></nav></body>"#;
        let r = parse_otw_search(&AO3, history);
        assert_eq!(r.works.iter().map(|w| (w.title.as_str(), w.marked_for_later)).collect::<Vec<_>>(), [("Later", Some(true)), ("Read", Some(false))]);
        assert!(r.has_more);
        assert_eq!(r.works[0].updated, "2025-01-01", "the work's date, not the visit's");

        // Bookmarks: the user's own, then others' that they saved or not.
        let marks = r#"<ol class="bookmark index group"><li id="bookmark_7" class="bookmark blurb group" role="article">
            <div class="header module"><h4 class="heading"><a href="/works/7">Mine</a> by <a rel="author" href="/users/d/pseuds/d">d</a></h4></div>
            <div class="own user module group"><h5 class="byline heading">Bookmarked by <a href="/users/me/pseuds/me/bookmarks">me</a></h5>
            <ul class="actions"><li><a href="/bookmarks/7/edit">Edit</a></li><li><a href="/bookmarks/7/confirm_delete">Delete</a></li></ul></div></li>
          <li id="bookmark_8" class="bookmark blurb group" role="article"><div class="header module"><h4 class="heading"><a href="/works/8">Saved one</a></h4></div>
            <ul class="actions" role="navigation"><li><a class="bookmark_form_trigger_for_8" href="/bookmarks/3/edit">Saved</a></li></ul><div class="user module group"></div></li>
          <li id="bookmark_9" class="bookmark blurb group" role="article"><div class="header module"><h4 class="heading"><a href="/works/9">Other</a></h4></div>
            <ul class="actions" role="navigation"><li><a class="bookmark_form_trigger_for_9" href="/works/9/bookmarks/new">Save</a></li></ul><div class="user module group"></div></li></ol>"#;
        let r = parse_otw_search(&AO3, marks);
        assert_eq!(r.works.iter().map(|w| w.bookmarked).collect::<Vec<_>>(), [Some(true), Some(true), Some(false)]);

        // Subscriptions (/users/me/subscriptions): a work, a series, an author, a deleted one.
        let subs = r#"<body class="logged-in"><h2 class="heading">My Subscriptions</h2><dl class="subscription index group">
          <dt><a href="/works/11">Sub Work</a> (Work) by <a rel="author" href="/users/e/pseuds/e">e</a></dt>
          <dd><form class="edit_subscription" action="/users/me/subscriptions/1" method="post"><input type="hidden" name="_method" value="delete"><input type="submit" value="Unsubscribe from Sub Work"></form></dd>
          <dt><a href="/series/12">Sub Series</a> (Series) by <a rel="author" href="/users/f/pseuds/f">f</a>, <a rel="author" href="/users/g/pseuds/G">G (g)</a></dt><dd></dd>
          <dt><a href="/users/h">h</a></dt><dd></dd>
          <dt>Gone</dt><dd></dd></dl>
          <div class="pagination"><a class="next_page" rel="next" href="/users/me/subscriptions?page=2">Next →</a></div></body>"#;
        let works = subscribed_works(subs);
        assert_eq!((works.works.len(), works.has_more), (1, true), "only works");
        let w = &works.works[0];
        assert_eq!((w.url.as_str(), w.title.as_str(), w.author.as_str(), w.subscribed), ("https://archiveofourown.org/works/11", "Sub Work", "e", Some(true)));
        let (lists, more) = subscribed_lists(subs);
        assert!(more);
        assert_eq!(lists.iter().map(|l| (&l.list, l.name.as_str(), l.owner.as_str())).collect::<Vec<_>>(), [
            (&ListRef::Series(12), "Sub Series", "f, G (g)"),
            (&ListRef::Author("h".into()), "h", "h"),
        ]);
    }

    #[test]
    fn profiles_and_buttons() {
        let profile = r#"<body class="logged-in"><div class="user home profile"><div class="primary header module"><h2 class="heading">h</h2>
          <ul class="navigation actions" role="navigation"><li><form class="ajax-create-destroy" id="new_subscription" action="/users/me/subscriptions" accept-charset="UTF-8" method="post">
            <input type="hidden" name="authenticity_token" value="tok" autocomplete="off" /><input autocomplete="off" type="hidden" value="42" name="subscription[subscribable_id]" id="subscription_subscribable_id" />
            <input autocomplete="off" type="hidden" value="User" name="subscription[subscribable_type]" id="subscription_subscribable_type" /><input type="submit" name="commit" value="Subscribe" /></form></li></ul></div>
          <h3 class="heading">Hello there</h3><div class="wrapper"><dl class="meta"><dt class="pseuds">My pseuds:</dt><dd class="pseuds"><a href="/users/h/pseuds/h">h</a></dd></dl></div>
          <div class="bio module"><h3 class="heading">Bio</h3><blockquote class="userstuff"><p>I write.</p><p>Mostly Naruto.</p></blockquote></div></div></body>"#;
        assert_eq!(parse_profile(profile, "h"), AuthorProfile { user: "h".into(), title: "Hello there".into(), bio: "I write.\n\nMostly Naruto.".into(), subscribed: Some(false) });
        let doc = scraper::Html::parse_document(profile);
        let (action, fields, subscribed) = subscription_form(&doc).unwrap();
        assert_eq!((action.as_str(), subscribed), ("/users/me/subscriptions", false));
        assert_eq!(fields, [("subscription[subscribable_id]".to_string(), "42".to_string()), ("subscription[subscribable_type]".to_string(), "User".to_string())]);
        let logged_out = parse_profile(r#"<body class="logged-out"><div class="user home profile"><div class="primary header module"><h2 class="heading">h</h2></div></div></body>"#, "h");
        assert_eq!((logged_out.subscribed, logged_out.bio.as_str()), (None, ""));
        // Your own profile without a title (profile/show): the "Actions" landmark is no title.
        let own = r#"<body class="logged-in"><div class="user home profile"><div class="primary header module"><h2 class="heading">me</h2></div>
          <h3 class="landmark heading">Actions</h3><ul class="navigation actions"><li><a href="/users/me/works/show_multiple">Edit My Works</a></li></ul></div></body>"#;
        assert_eq!(parse_profile(own, "me").title, "");

        // An expired log-in fails the user's own lists, never others' bookmarks.
        let (c, me) = (Some("cookie"), Some("me"));
        assert!(own_list(&ListRef::History("me".into()), c, me) && own_list(&ListRef::Bookmarks("me".into()), c, me));
        assert!(!own_list(&ListRef::Bookmarks("someone".into()), c, me));
        assert!(!own_list(&ListRef::Bookmarks("me".into()), None, me) && !own_list(&ListRef::Bookmarks("".into()), c, Some("")));
        assert_eq!((user_of("Fishy Pen (Stand_of_Fish)"), user_of(" Ann ")), ("Stand_of_Fish", "Ann"));

        // A work page's actions (works/_work_header_navigation).
        let work = r##"<ul class="work navigation actions">
          <li class="bookmark"><a class="bookmark_form_placement_open" href="#bookmark-form">Edit Bookmark</a><a class="hidden bookmark_form_placement_close" href="#">Cancel Bookmark</a></li>
          <li class="mark"><form class="button_to" method="post" action="/works/3/mark_as_read"><input type="hidden" name="_method" value="patch" autocomplete="off" /><button type="submit">Mark as Read</button><input type="hidden" name="authenticity_token" value="x" autocomplete="off" /></form></li>
          <li class="subscribe"><form class="ajax-create-destroy" id="edit_subscription_77" action="/users/me/subscriptions/77" method="post"><input type="hidden" name="_method" value="delete" autocomplete="off" /><input type="hidden" name="authenticity_token" value="x" />
            <input type="hidden" value="3" name="subscription[subscribable_id]" /><input type="hidden" value="Work" name="subscription[subscribable_type]" /><input type="submit" name="commit" value="Unsubscribe" /></form></li></ul>"##;
        assert_eq!(work_state(&scraper::Html::parse_document(work)), (Some(true), Some(true), Some(true)));
        let fresh = work.replace("mark_as_read", "mark_for_later").replace("Edit Bookmark", "Bookmark").replace(r#"<input type="hidden" name="_method" value="delete" autocomplete="off" />"#, "");
        assert_eq!(work_state(&scraper::Html::parse_document(&fresh)), (Some(false), Some(false), Some(false)));
        assert_eq!(work_state(&scraper::Html::parse_document("<ul></ul>")), (None, None, None), "logged out, or the user's own work");
    }

    #[test]
    fn links_to_the_users_pages() {
        let ao3 = "https://archiveofourown.org";
        for (link, list) in [
            ("/users/me/readings?show=to-read", ListRef::MarkedForLater("me".into())),
            ("/users/me/readings?page=2&show=to-read", ListRef::MarkedForLater("me".into())),
            ("/users/me/readings", ListRef::History("me".into())),
            ("/users/me/subscriptions?type=works", ListRef::Subscriptions("me".into())),
            ("/users/h", ListRef::Author("h".into())),
            ("/users/h/works?page=2", ListRef::Author("h".into())),
            ("/users/h/profile", ListRef::Author("h".into())),
            ("/users/Stand_of_Fish/pseuds/Fishy%20Pen/works", ListRef::Author("Fishy Pen (Stand_of_Fish)".into())),
        ] {
            assert_eq!(ListRef::parse(&format!("{ao3}{link}")), Some(list.clone()), "{link}");
            // A list's own link reads back as the same list.
            assert_eq!(ListRef::parse(&list.url()), Some(list), "{link}");
        }
        assert_eq!(ListRef::parse(&format!("{ao3}/users/h/series")), None, "a list of lists");
        let pseud = ListRef::Bookmarks("Fishy Pen (Stand_of_Fish)".into());
        assert_eq!(pseud.url(), format!("{ao3}/users/Stand_of_Fish/pseuds/Fishy%20Pen/bookmarks"));
        assert_eq!(ListRef::parse(&pseud.url()), Some(pseud));
        assert_eq!(ListRef::Bookmarks("GingerAnn".into()).url(), format!("{ao3}/users/GingerAnn/bookmarks"), "groups keep their links");
        assert_eq!(decode("Caf%C3%A9%20x%zz"), "Café x%zz");
    }

    /// The new filters change AO3's count, and AO3 searches on filters alone, live:
    /// `FANDER_DATA_DIR=$(mktemp -d) cargo test -p fander-core live_filters -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_filters() {
        let base = Search { fandom: "Naruto".into(), rating: "Teen".into(), ..Default::default() };
        let searches = [
            ("Naruto, Teen", base.clone()),
            ("+ M/M, No warnings apply", Search { categories: vec!["23".into()], warnings: vec!["16".into()], ..base.clone() }),
            ("+ kudos 1000+, comments >100, in progress", Search { kudos: "1000+".into(), comments: ">100".into(), complete: "F".into(), ..base.clone() }),
            ("filters alone: Not Rated, one chapter, 50k+ kudos", Search { rating: "Not Rated".into(), single_chapter: true, kudos: "50k+".into(), ..Default::default() }),
        ];
        for (i, (label, q)) in searches.iter().enumerate() {
            if i > 0 {
                std::thread::sleep(Duration::from_secs(5));
            }
            let t = Instant::now();
            let r = search(SearchSite::Ao3, q, 1, None).unwrap();
            println!("{label}: {} works in {:?}", r.total, t.elapsed());
            assert!(r.total > 0, "{label}");
        }
    }

    #[test]
    fn popular_tags_of_a_fandom() {
        let page = r#"<form><dl>
          <dd id="include_relationship_tags" class="expandable relationship tags"><ul>
            <li><label for="a"><input type="checkbox" value="14298" /><span class="indicator" aria-hidden="true"></span><span>Hatake Kakashi/Umino Iruka (7750)</span></label></li>
            <li><label for="b"><input type="checkbox" value="1" /><span class="indicator"></span><span>Umino Iruka &amp; Uzumaki Naruto (415)</span></label></li>
          </ul></dd>
          <dd id="include_character_tags"><ul><li><label><span></span><span>Umino Iruka (7900)</span></label></li></ul></dd>
          <dd id="exclude_character_tags"><ul><li><label><span></span><span>Not This (1)</span></label></li></ul></dd>
        </dl></form>"#;
        let p = parse_popular(page);
        assert_eq!(p.relationships, [("Hatake Kakashi/Umino Iruka".to_string(), 7750), ("Umino Iruka & Uzumaki Naruto".to_string(), 415)]);
        assert_eq!(p.characters, [("Umino Iruka".to_string(), 7900)]);
        assert!(p.freeforms.is_empty());
    }

    /// `cargo test -p fander-core live_popular -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_popular() {
        let t = Instant::now();
        let p = popular_tags("Naruto", None).unwrap();
        println!("{:?} in {:?}", &p.relationships[..3], t.elapsed());
        assert_eq!(p.relationships.len(), 10);
        let t = Instant::now();
        assert_eq!(popular_tags("Naruto", None).unwrap(), p);
        assert!(t.elapsed() < Duration::from_millis(50), "second time from disk");
    }

    #[test]
    fn stats_dates_and_tag_pages() {
        let blurb = r#"<html><body><h2 class="heading">1 - 20 of 78,244 Works in <a class="tag">Draco Malfoy/Harry Potter</a></h2>
          <ol class="work index group"><li class="work blurb group" role="article"><div class="header module">
            <h4 class="heading"><a href="/works/5">Fic</a> by <a rel="author" href="/users/a">a</a></h4><p class="datetime">03 Feb 2024</p></div>
            <dl class="stats"><dd class="words">1,200</dd><dd class="chapters">2/2</dd><dd class="kudos"><a href="/k">3,456</a></dd><dd class="hits">78,901</dd></dl>
          </li></ol><ol class="pagination actions"><li class="next"><a href="/tags/x/works?page=2">Next</a></li></ol></body></html>"#;
        let r = parse_otw_search(&AO3, blurb);
        assert_eq!((r.total, r.has_more), (78244, true));
        let w = &r.works[0];
        assert_eq!((w.likes, w.reads, w.updated.as_str()), (3456, 78901, "2024-02-03"));
        assert_eq!(w.facts(), ["3.5k kudos", "78k hits", "Updated 2024-02-03"]);
        assert_eq!((w.sort_key("kudos_count"), w.sort_key("revised_at"), w.sort_key("_score")), (Some(3456), Some(20240203), None));
        assert_eq!(iso_date("not a date"), "not a date");

        let one = Search { relationship: "Draco Malfoy/Harry Potter".into(), ..Default::default() };
        assert_eq!(ao3_tag_page(&one, 2).unwrap(), "https://archiveofourown.org/tags/Draco%20Malfoy%2As%2AHarry%20Potter/works?view_adult=true&page=2");
        assert!(ao3_tag_page(&Search { fandom: "Naruto".into(), sort: "revised_at".into(), ..Default::default() }, 1).is_some());
        // A ship already says its fandom: Naruto + Kakashi/Iruka is the ship's own page.
        assert_eq!(ao3_tag_page(&Search { fandom: "Naruto".into(), ..one.clone() }, 1), ao3_tag_page(&one, 1));
        assert!(!otw_search_url(&AO3, &Search { fandom: "Naruto".into(), characters: "Tenten".into(), ..Default::default() }, 1).contains("fandom_names"));
        assert!(otw_search_url(&AO3, &Search { fandom: "Naruto".into(), tags: "Fluff".into(), ..Default::default() }, 1).contains("fandom_names%5D=Naruto"));
        // Anything more than one tag goes through search.
        assert!(ao3_tag_page(&Search { tags: "Fluff".into(), ..one.clone() }, 1).is_none());
        assert!(ao3_tag_page(&Search { complete: "T".into(), ..one.clone() }, 1).is_none());
        assert!(ao3_tag_page(&Search { sort: "kudos_count".into(), ..one.clone() }, 1).is_none());
        assert!(ao3_tag_page(&Search { words: "magic".into(), ..one }, 1).is_none());
    }

    #[test]
    fn builds_and_parses_otw_search() {
        let q = Search {
            words: "kakashi sensei".into(),
            relationship: "Hatake Kakashi/Umino Iruka".into(),
            tags: "Fluff, Slow Burn".into(),
            rating: "Teen".into(),
            complete: "T".into(),
            ..Default::default()
        };
        let url = otw_search_url(&AO3, &q, 2);
        assert!(url.contains("page=2"));
        assert!(url.contains("work_search%5Bquery%5D=kakashi%20sensei"));
        assert!(url.contains("work_search%5Brelationship_names%5D=Hatake%20Kakashi%2FUmino%20Iruka"));
        assert!(url.contains("work_search%5Brating_ids%5D=11"));
        assert!(otw_search_url(&SQUIDGE, &q, 1).contains("work_search%5Brating_ids%5D=1063754177"));
        assert!(SearchSite::Wattpad.url(&q).ends_with("/search/kakashi%20sensei%20Fluff%20Slow%20Burn%20Hatake%20Umino"));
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


