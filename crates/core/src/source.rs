//! Downloading stories. Runs on the user's machine with their own IP (and AO3
//! session cookie, if they set one), so no backend is involved.

use anyhow::{Context, Result, anyhow, bail};
use std::time::Duration;
use ureq::Agent;

const BROWSER_UA: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0";
const MAX_BOOK_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub enum Site {
    /// AO3 work id.
    Ao3(u64),
    /// Anything else goes through FicHub (FanFiction.net, SpaceBattles, Royal Road...).
    FicHub,
}

pub fn detect(url: &str) -> Result<Site> {
    let url = url.trim();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        bail!("Not a URL: {url}");
    }
    if url.contains("archiveofourown.org") || url.contains("ao3.org") {
        let id = url
            .split("/works/")
            .nth(1)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|digits| digits.parse().ok())
            .ok_or_else(|| anyhow!("AO3 link has no /works/<id>: {url}"))?;
        return Ok(Site::Ao3(id));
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
    /// Absolute download URL: EPUB, or AO3's HTML when that is all it offers.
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

/// Looks a story up without downloading the book.
pub fn fetch_info(url: &str, ao3_cookie: Option<&str>) -> Result<StoryInfo> {
    let agent = agent();
    let url = url.trim();
    match detect(url)? {
        Site::Ao3(id) => {
            let page_url = format!("https://archiveofourown.org/works/{id}?view_adult=true");
            let page = String::from_utf8_lossy(&get(&agent, &page_url, ao3_cookie)?).into_owned();
            let mut info = parse_ao3(&page)
                .ok_or_else(|| anyhow!("No EPUB link on AO3 work {id}. It may be restricted to logged-in users: add your AO3 session in Settings."))?;
            info.url = format!("https://archiveofourown.org/works/{id}");
            Ok(info)
        }
        Site::FicHub => {
            let mut resp = agent
                .get("https://fichub.net/api/v0/epub")
                .query("q", url)
                .header("User-Agent", "fander/0.1 (local reader app)")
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
    /// File type `download` returns: "epub", or "html" for AO3's HTML-only downloads.
    pub fn format(&self) -> &'static str {
        if self.download_url.split('?').next().is_some_and(|p| p.ends_with(".html")) { "html" } else { "epub" }
    }
}

/// Downloads the book a `fetch_info` result points to, in `info.format()`.
pub fn download(info: &StoryInfo, ao3_cookie: Option<&str>) -> Result<Vec<u8>> {
    let cookie = if info.site == "Archive of Our Own" { ao3_cookie } else { None };
    let bytes = get(&agent(), &info.download_url, cookie)?;
    match info.format() {
        "html" => ensure_html(&bytes)?,
        _ => ensure_zip(&bytes)?,
    }
    Ok(bytes)
}

fn parse_ao3(page: &str) -> Option<StoryInfo> {
    use scraper::{Html, Selector};
    let doc = Html::parse_document(page);
    let sel = |s: &str| Selector::parse(s).unwrap();
    let text = |s: &str| {
        doc.select(&sel(s)).next().map(|e| e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "))
    };
    let all = |s: &str| doc.select(&sel(s)).map(|e| e.text().collect::<String>().trim().to_string()).collect::<Vec<_>>();
    // EPUB when offered; AO3 sometimes turns it off and leaves only HTML.
    let downloads: Vec<&str> =
        doc.select(&sel("a[href]")).filter_map(|a| a.value().attr("href")).filter(|h| h.starts_with("/downloads/")).collect();
    let href = downloads.iter().find(|h| h.contains(".epub")).or_else(|| downloads.iter().find(|h| h.contains(".html")))?;
    let chapters = text("dd.stats dd.chapters").or_else(|| text("dd.chapters")).unwrap_or_default();
    let status = match chapters.split_once('/') {
        Some((done, total)) if done.trim() == total.trim() => "Complete",
        Some(_) => "In progress",
        None => "",
    };
    let mut tags = all("dd.relationship.tags a.tag");
    tags.extend(all("dd.freeform.tags a.tag"));
    let summary = doc
        .select(&sel("div.summary blockquote.userstuff p, div.summary blockquote.userstuff"))
        .map(|e| e.text().collect::<String>().trim().to_string())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>();
    Some(StoryInfo {
        url: String::new(),
        site: "Archive of Our Own".into(),
        title: text("h2.title").unwrap_or_default(),
        author: all("h3.byline a[rel=author]").join(", "),
        // Paragraphs if present, else the whole blockquote.
        summary: if summary.len() > 1 { summary[1..].join("\n\n") } else { summary.join("") },
        fandoms: all("dd.fandom.tags a.tag"),
        tags,
        rating: text("dd.rating.tags a.tag").unwrap_or_default(),
        words: text("dd.stats dd.words").or_else(|| text("dd.words")).unwrap_or_default().replace([',', ' '], "").parse().unwrap_or(0),
        chapters,
        status: status.into(),
        download_url: format!("https://archiveofourown.org{}", href.replace("&amp;", "&")),
    })
}

/// AO3 work search filters. Empty fields are left out.
#[derive(Debug, Clone, Default)]
pub struct Ao3Search {
    /// Free text: titles, summaries, authors, tags.
    pub words: String,
    pub fandom: String,
    /// Comma-separated tags of any kind (characters, relationships, freeforms).
    pub tags: String,
    /// AO3 rating id: "10" General, "11" Teen, "12" Mature, "13" Explicit, "9" Not Rated; empty = any.
    pub rating: String,
    pub complete_only: bool,
    /// AO3 sort column: "_score", "kudos_count", "revised_at", "word_count", "hits".
    pub sort: String,
    /// 1-based.
    pub page: u32,
}

/// One page of AO3 search results.
#[derive(Debug, Clone, Default)]
pub struct SearchPage {
    /// Lookups without a download link: add them with `fetch_info` on `url`.
    pub works: Vec<StoryInfo>,
    pub total: u64,
    pub has_more: bool,
}

/// Searches AO3 (20 works per page). AO3 itself takes 10-40 s per page.
pub fn search_ao3(q: &Ao3Search, ao3_cookie: Option<&str>) -> Result<SearchPage> {
    let page = String::from_utf8_lossy(&get(&agent(), &ao3_search_url(q), ao3_cookie)?).into_owned();
    Ok(parse_ao3_search(&page))
}

fn ao3_search_url(q: &Ao3Search) -> String {
    let enc = |v: &str| v.trim().bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        b' ' => "+".into(),
        _ => format!("%{b:02X}"),
    }).collect::<String>();
    let mut url = format!("https://archiveofourown.org/works/search?view_adult=true&page={}", q.page.max(1));
    let sort = if q.sort.is_empty() { "_score" } else { &q.sort };
    for (key, val) in [
        ("query", q.words.as_str()),
        ("fandom_names", &q.fandom),
        ("other_tag_names", &q.tags),
        ("rating_ids", &q.rating),
        ("complete", if q.complete_only { "T" } else { "" }),
        ("sort_column", sort),
    ] {
        if !val.trim().is_empty() {
            url += &format!("&work_search%5B{key}%5D={}", enc(val));
        }
    }
    url
}

fn parse_ao3_search(page: &str) -> SearchPage {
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
                url: format!("https://archiveofourown.org/works/{id}"),
                site: "Archive of Our Own".into(),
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
                status: match chapters.split_once('/') {
                    Some((done, total)) if done.trim() == total.trim() => "Complete".into(),
                    Some(_) => "In progress".into(),
                    None => String::new(),
                },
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

/// GET with browser-like headers. Retries dropped connections, rate limits and gateway errors
/// (AO3 is slow and bursty: 502/504/525 and resets are common and usually pass on a retry).
fn get(agent: &Agent, url: &str, cookie: Option<&str>) -> Result<Vec<u8>> {
    const TRIES: u32 = 4;
    let mut wait = 3;
    for attempt in 1.. {
        let mut req = agent
            .get(url)
            .header("User-Agent", BROWSER_UA)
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
            bail!("The site is limiting requests from your connection (HTTP 429). Wait a few minutes and try again.");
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

fn ensure_html(bytes: &[u8]) -> Result<()> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
    // AO3's download has the work in #chapters; anything else is an error or login page.
    if !head.contains("<html") || !String::from_utf8_lossy(bytes).contains("id=\"chapters\"") {
        bail!("Download is not an AO3 story page (site returned an error page?)");
    }
    Ok(())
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
        assert_eq!(detect("https://archiveofourown.org/works/123/chapters/456").unwrap(), Site::Ao3(123));
        assert_eq!(detect(" https://archiveofourown.org/works/9?x=1 ").unwrap(), Site::Ao3(9));
        assert_eq!(detect("https://www.fanfiction.net/s/5782108/1/").unwrap(), Site::FicHub);
        assert!(detect("archiveofourown.org/works/1").is_err());
        assert!(detect("https://archiveofourown.org/tags/x").is_err());
    }

    #[test]
    fn parses_ao3_work_page() {
        let page = r#"<html><body>
            <li class="download"><a href="/downloads/123/My%20Fic.epub?updated_at=17">EPUB</a></li>
            <dl class="work meta group">
              <dd class="rating tags"><ul><li><a class="tag" href="/x">Teen And Up Audiences</a></li></ul></dd>
              <dd class="fandom tags"><ul><li><a class="tag">Naruto</a></li></ul></dd>
              <dd class="relationship tags"><ul><li><a class="tag">Hatake Kakashi/Umino Iruka</a></li></ul></dd>
              <dd class="freeform tags"><ul><li><a class="tag">Fluff</a></li><li><a class="tag">Slow Burn</a></li></ul></dd>
              <dd class="stats"><dl class="stats"><dt class="words">Words:</dt><dd class="words">12,345</dd>
                <dt class="chapters">Chapters:</dt><dd class="chapters"><a href="/c">3</a>/?</dd></dl></dd>
            </dl>
            <div class="preface group"><h2 class="title heading">
                My Fic
            </h2><h3 class="byline heading"><a rel="author" href="/users/a">Author A</a></h3>
            <div class="summary module"><h3 class="heading">Summary:</h3>
              <blockquote class="userstuff"><p>First line.</p><p>Second line.</p></blockquote></div></div>
            </body></html>"#;
        let i = parse_ao3(page).unwrap();
        assert_eq!(i.title, "My Fic");
        assert_eq!(i.author, "Author A");
        assert_eq!(i.rating, "Teen And Up Audiences");
        assert_eq!(i.fandoms, ["Naruto"]);
        assert_eq!(i.tags, ["Hatake Kakashi/Umino Iruka", "Fluff", "Slow Burn"]);
        assert_eq!(i.words, 12345);
        assert_eq!(i.chapters, "3/?");
        assert_eq!(i.status, "In progress");
        assert_eq!(i.summary, "First line.\n\nSecond line.");
        assert_eq!(i.download_url, "https://archiveofourown.org/downloads/123/My%20Fic.epub?updated_at=17");
        assert_eq!(i.format(), "epub");
        assert!(parse_ao3("<html>no link</html>").is_none());

        // HTML-only downloads (AO3 with EPUB turned off).
        let html_only = page.replace("My%20Fic.epub?updated_at=17\">EPUB", "My%20Fic.html?updated_at=17\">HTML");
        let i = parse_ao3(&html_only).unwrap();
        assert_eq!(i.download_url, "https://archiveofourown.org/downloads/123/My%20Fic.html?updated_at=17");
        assert_eq!(i.format(), "html");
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
    fn builds_and_parses_ao3_search() {
        let q = Ao3Search { words: "kakashi sensei".into(), tags: "Fluff, Slow Burn".into(), complete_only: true, page: 2, ..Default::default() };
        let url = ao3_search_url(&q);
        assert!(url.contains("page=2"));
        assert!(url.contains("work_search%5Bquery%5D=kakashi+sensei"));
        assert!(url.contains("work_search%5Bother_tag_names%5D=Fluff%2C+Slow+Burn"));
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
        let r = parse_ao3_search(page);
        assert_eq!((r.total, r.has_more, r.works.len()), (52232, true, 1));
        let w = &r.works[0];
        assert_eq!(w.url, "https://archiveofourown.org/works/8211566");
        assert_eq!((w.title.as_str(), w.author.as_str()), ("Of Harrowed Hearts", "Sable_Scribe"));
        assert_eq!(w.fandoms, ["Naruto"]);
        assert_eq!(w.tags, ["Uchiha Sasuke/Uzumaki Naruto", "Hatake Kakashi", "Fix-It"]);
        assert_eq!((w.rating.as_str(), w.words, w.chapters.as_str(), w.status.as_str()), ("Teen And Up Audiences", 247273, "37/?", "In progress"));
        assert_eq!(w.summary, "One.\n\nTwo.");
        assert!(!parse_ao3_search("<html></html>").has_more);
    }
}
