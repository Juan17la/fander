//! The Dart-facing API: a thin layer over `fander-core`. Only plain data crosses the bridge;
//! the library and the narrator live in process-wide singletons, books are opaque handles.
//! Text offsets sent to Dart are UTF-16 code units (what Dart strings index by), not bytes.

use crate::frb_generated::StreamSink;
use anyhow::{Context, Result, bail};
use fander_core::{book, library, paths, source, translate, tts};
use flutter_rust_bridge::frb;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, OnceLock};

static LIBRARY: OnceLock<Mutex<library::Library>> = OnceLock::new();
static SPEAKER: LazyLock<tts::Speaker> = LazyLock::new(tts::Speaker::new);
static TRANSLATOR: LazyLock<translate::Translator> = LazyLock::new(translate::Translator::new);

#[frb(init)]
pub fn init_app() {
    // Not frb's default (Trace): html5ever logs every character it parses at that level.
    flutter_rust_bridge::setup_log_to_console(log::LevelFilter::Info);
    flutter_rust_bridge::setup_backtrace();
    translate::init_threads();
    // Android drops stderr, so panics (e.g. in the narrator thread) would vanish without this.
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}");
        prev(info);
    }));
}

/// Call once at startup with the app's private data folder (path_provider), before anything else.
pub fn open_library(data_dir: String) -> Result<()> {
    paths::set_data_dir(PathBuf::from(data_dir));
    if LIBRARY.get().is_none() {
        let _ = LIBRARY.set(Mutex::new(library::Library::open_default()?));
    }
    Ok(())
}

fn with_lib<T>(f: impl FnOnce(&library::Library) -> Result<T>) -> Result<T> {
    f(&LIBRARY.get().context("library not opened")?.lock().unwrap())
}

// ---------- library ----------

pub struct BookEntry {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub site: String,
    pub fandoms: Vec<String>,
    pub tags: Vec<String>,
    pub summary: String,
    pub rating: String,
    pub status: String,
    pub chapters: i64,
    pub words: i64,
    pub source_url: Option<String>,
    pub path: String,
    pub chapter: i64,
    pub block: i64,
    pub progress: f64,
    /// Kudos/votes and hits/reads when downloaded (0 if unknown), and the site's cover image link (empty: generated cover).
    pub likes: i64,
    pub reads: i64,
    pub cover: String,
}

pub fn list_books() -> Result<Vec<BookEntry>> {
    with_lib(|lib| {
        Ok(lib
            .list()?
            .into_iter()
            .map(|e| BookEntry {
                id: e.id,
                title: e.meta.title,
                author: e.meta.author,
                site: e.meta.site,
                fandoms: e.meta.fandoms,
                tags: e.meta.tags,
                summary: e.meta.summary,
                rating: e.meta.rating,
                status: e.meta.status,
                chapters: e.meta.chapters,
                words: e.meta.words,
                source_url: e.source_url,
                path: e.path.to_string_lossy().into_owned(),
                chapter: e.chapter,
                block: e.block,
                progress: e.progress,
                likes: e.meta.likes,
                reads: e.meta.reads,
                cover: e.meta.cover,
            })
            .collect())
    })
}

pub fn remove_book(id: i64) -> Result<()> {
    with_lib(|lib| lib.remove(id))
}

pub fn set_progress(id: i64, chapter: u32, block: u32, progress: f64) -> Result<()> {
    with_lib(|lib| lib.set_progress(id, chapter as usize, block as usize, progress))
}

pub fn get_setting(key: String) -> Result<Option<String>> {
    with_lib(|lib| Ok(lib.setting(&key)))
}

pub fn set_setting(key: String, value: String) -> Result<()> {
    with_lib(|lib| lib.set_setting(&key, &value))
}

/// Logs in to AO3 with the name (or email) and password the user typed, and keeps the session
/// (never the password) for searches and downloads. Returns the user name.
pub fn log_in_ao3(login: String, password: String) -> Result<String> {
    let (user, cookie) = source::ao3_login(&login, &password)?;
    with_lib(|lib| {
        lib.set_setting("ao3_cookie", &cookie)?;
        lib.set_setting("ao3_user", &user)
    })?;
    Ok(user)
}

/// Forgets the AO3 session on this device.
pub fn log_out_ao3() -> Result<()> {
    with_lib(|lib| {
        lib.set_setting("ao3_cookie", "")?;
        lib.set_setting("ao3_user", "")
    })
}

fn ao3_cookie() -> Option<String> {
    with_lib(|lib| Ok(lib.setting("ao3_cookie"))).ok().flatten().filter(|c| !c.trim().is_empty())
}

/// Leaves kudos on an AO3 work (`url` is the book's source link) as the logged-in user. False: already left.
pub fn ao3_kudos(url: String) -> Result<bool> {
    source::ao3_kudos(&url, &ao3_cookie().unwrap_or_default())
}

/// Bookmarks an AO3 work on the user's account.
pub fn ao3_bookmark(url: String, notes: String, private: bool) -> Result<()> {
    source::ao3_bookmark(&url, &ao3_cookie().unwrap_or_default(), &notes, private)
}

/// Puts an AO3 work on the user's Marked for Later list (`later`) or takes it off. False: it
/// already was (or wasn't) there.
pub fn ao3_mark_for_later(url: String, later: bool) -> Result<bool> {
    source::ao3_mark_for_later(&url, &ao3_cookie().unwrap_or_default(), later)
}

/// Subscribes to (or unsubscribes from) an AO3 work, series or author; `url` is the work's link,
/// a series `ListHit`/`ListLink` url, or an `AuthorProfile`'s `works_url`. False: already so.
pub fn ao3_subscribe(url: String, subscribe: bool) -> Result<bool> {
    source::ao3_subscribe(&url, &ao3_cookie().unwrap_or_default(), subscribe)
}

/// Comments on a chapter (0-based, as the reader counts them) of an AO3 work.
pub fn ao3_comment(url: String, chapter: u32, text: String) -> Result<()> {
    source::ao3_comment(&url, chapter as usize, &ao3_cookie().unwrap_or_default(), &text)
}

/// One comment on an AO3 work: author, "Chapter 3" (empty for one-chapter works), "15 Nov 2018", plain text.
pub struct CommentInfo {
    pub author: String,
    pub chapter: String,
    pub date: String,
    pub text: String,
}

pub struct CommentsPage {
    pub comments: Vec<CommentInfo>,
    pub has_more: bool,
}

/// One page (1-based) of an AO3 work's comments, replies left out.
pub fn ao3_comments(url: String, page: u32) -> Result<CommentsPage> {
    let (list, has_more) = source::ao3_comments(&url, page, ao3_cookie().as_deref())?;
    let comments = list.into_iter().map(|c| CommentInfo { author: c.author, chapter: c.chapter, date: c.date, text: c.text }).collect();
    Ok(CommentsPage { comments, has_more })
}

/// Imports an EPUB/HTML/TXT file; returns the new book id.
pub fn import_file(path: String) -> Result<i64> {
    let inc = library::Incoming::from_file(&PathBuf::from(path))?;
    with_lib(|lib| lib.add(inc))
}

/// Looks up, downloads and stores a story in one go (re-downloading updates in place). Returns the book id.
pub fn add_from_url(url: String) -> Result<i64> {
    let inc = library::Incoming::from_url(&url, ao3_cookie().as_deref())?;
    with_lib(|lib| lib.add(inc))
}

// ---------- add story: look up, preview, download ----------

/// A looked-up story, ready to download.
#[frb(opaque)]
pub struct Lookup {
    info: source::StoryInfo,
}

pub struct StoryPreview {
    pub url: String,
    pub site: String,
    pub title: String,
    pub author: String,
    pub summary: String,
    pub fandoms: Vec<String>,
    pub tags: Vec<String>,
    pub rating: String,
    pub words: i64,
    pub chapters: String,
    pub status: String,
    /// Kudos or votes, hits or reads, and the last update ("YYYY-MM-DD"); 0 or empty if unknown.
    pub likes: i64,
    pub reads: i64,
    pub updated: String,
    /// The same in the site's words, e.g. "1.2k kudos", "34k hits", "Updated 2024-04-10".
    pub facts: Vec<String>,
    /// Cover image link (Wattpad); empty means a generated cover.
    pub cover: String,
    /// AO3 only, empty or 0 when unknown: language name, archive warnings, categories ("F/M, M/M"),
    /// comments and public bookmarks.
    pub language: String,
    pub warnings: Vec<String>,
    pub category: String,
    pub comments: i64,
    pub bookmarks: i64,
    /// Whether the logged-in user has this AO3 work marked for later, bookmarked or subscribed,
    /// when the page it came from shows it (their own lists, others' bookmarks); null when not.
    pub marked_for_later: Option<bool>,
    pub bookmarked: Option<bool>,
    pub subscribed: Option<bool>,
    /// Id of the copy already in the library, if any (downloading updates it).
    pub existing_id: Option<i64>,
}

/// The story link in what was typed or pasted into the search box, if it is one ("https://" added
/// when missing); anything else is a search.
#[frb(sync)]
pub fn as_link(text: String) -> Option<String> {
    source::as_link(&text)
}

pub fn look_up(url: String) -> Result<Lookup> {
    Ok(Lookup { info: source::fetch_info(&url, ao3_cookie().as_deref())? })
}

fn preview_of(i: &source::StoryInfo) -> StoryPreview {
    StoryPreview {
        url: i.url.clone(),
        site: i.site.clone(),
        title: i.title.clone(),
        author: i.author.clone(),
        summary: i.summary.clone(),
        fandoms: i.fandoms.clone(),
        tags: i.tags.clone(),
        rating: i.rating.clone(),
        words: i.words as i64,
        chapters: i.chapters.clone(),
        status: i.status.clone(),
        likes: i.likes as i64,
        reads: i.reads as i64,
        updated: i.updated.clone(),
        facts: i.facts(),
        cover: i.cover.clone(),
        language: i.language.clone(),
        warnings: i.warnings.clone(),
        category: i.category.clone(),
        comments: i.comments as i64,
        bookmarks: i.bookmarks as i64,
        marked_for_later: i.marked_for_later,
        bookmarked: i.bookmarked,
        subscribed: i.subscribed,
        existing_id: with_lib(|lib| lib.find_by_url(&i.url)).ok().flatten(),
    }
}

// ---------- find stories (search on several sites) ----------

/// A website that can be searched.
pub struct SiteInfo {
    pub name: String,
}

/// `rating`: "", "General", "Teen", "Mature", "Explicit" or (AO3 alone) "Not Rated". `sort`: a column
/// of `search_sorts` (or `search_ao3_sorts` for AO3 alone). Fandoms, relationships, characters and
/// tags are comma-separated AO3 tag names. Fields marked "AO3 only" are cleared by
/// `search_for_sites` when Wattpad is searched too.
pub struct SearchQuery {
    pub words: String,
    /// Words in the title; creator names, comma-separated (both AO3 only).
    pub title: String,
    pub creators: String,
    pub fandom: String,
    pub relationship: String,
    pub characters: String,
    pub tags: String,
    pub rating: String,
    /// A value of `search_completion`: "" any, "T" complete, "F" in progress.
    pub complete: String,
    /// One-chapter works only (AO3 only).
    pub single_chapter: bool,
    /// Values of `search_warnings` and of `search_categories` (AO3 only).
    pub warnings: Vec<String>,
    pub categories: Vec<String>,
    pub sort: String,
    /// A value of `search_sort_directions` (AO3 only); empty lets AO3 pick.
    pub sort_direction: String,
    /// Tags to leave out; a code of `search_languages` (or `search_ao3_languages`, AO3 only); a range
    /// of `search_lengths` or typed (see `number_range`); a value of `search_crossovers` (AO3 only);
    /// authors and summary words to hide (comma-separated).
    pub exclude: String,
    pub language: String,
    pub length: String,
    pub crossover: String,
    pub hide_authors: String,
    pub hide_words: String,
    /// Typed ranges (see `number_range`) of hits, kudos, comments and bookmarks, and when last
    /// updated (see `date_range`), all AO3 only.
    pub hits: String,
    pub kudos: String,
    pub comments: String,
    pub bookmarks: String,
    pub updated: String,
}

pub struct SearchResults {
    /// Add one with `add_from_url(url)`.
    pub works: Vec<StoryPreview>,
    pub total: i64,
    pub has_more: bool,
    /// Works on this page the user's own filters hid.
    pub hidden: i64,
}

#[frb(sync)]
pub fn search_sites() -> Vec<SiteInfo> {
    source::SearchSite::ALL.iter().map(|s| SiteInfo { name: s.name().into() }).collect()
}

/// Languages a search can ask for: (label, code).
#[frb(sync)]
pub fn search_languages() -> Vec<(String, String)> {
    source::LANGUAGES.iter().map(|(l, c, _)| (l.to_string(), c.to_string())).collect()
}

/// Lengths a search can ask for: (label, range).
#[frb(sync)]
pub fn search_lengths() -> Vec<(String, String)> {
    source::LENGTHS.iter().map(|(l, r)| (l.to_string(), r.to_string())).collect()
}

/// AO3's crossover choices: (label, value).
#[frb(sync)]
pub fn search_crossovers() -> Vec<(String, String)> {
    source::CROSSOVERS.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect()
}

/// How results can be ordered: (label, sort column). Only AO3 sorts on its side.
#[frb(sync)]
pub fn search_sorts() -> Vec<(String, String)> {
    source::SORTS.iter().map(|(l, c)| (l.to_string(), c.to_string())).collect()
}

fn pairs(table: &[(&str, &str)]) -> Vec<(String, String)> {
    table.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect()
}

/// Every order AO3 sorts by, for AO3 alone: (label, sort column).
#[frb(sync)]
pub fn search_ao3_sorts() -> Vec<(String, String)> {
    pairs(&source::AO3_SORTS)
}

/// AO3's sort directions: (label, value). Unset, AO3 picks (A to Z for Creator and Title, otherwise highest or newest first).
#[frb(sync)]
pub fn search_sort_directions() -> Vec<(String, String)> {
    pairs(&source::SORT_DIRECTIONS)
}

/// AO3's ratings, for AO3 alone: "Not Rated" and the four every site has.
#[frb(sync)]
pub fn search_ao3_ratings() -> Vec<String> {
    source::AO3_RATINGS.iter().map(|r| r.to_string()).collect()
}

/// AO3's archive warnings: (label, id). Several picked find works with all of them.
#[frb(sync)]
pub fn search_warnings() -> Vec<(String, String)> {
    pairs(&source::WARNINGS)
}

/// AO3's categories: (label, id). Several picked find works with all of them.
#[frb(sync)]
pub fn search_categories() -> Vec<(String, String)> {
    pairs(&source::CATEGORIES)
}

/// Finished or not: (label, value).
#[frb(sync)]
pub fn search_completion() -> Vec<(String, String)> {
    pairs(&source::COMPLETION)
}

/// Every language AO3 has: (label, code). `search_languages` are the ones Wattpad has too.
#[frb(sync)]
pub fn search_ao3_languages() -> Vec<(String, String)> {
    pairs(&source::AO3_LANGUAGES)
}

/// A typed number range in AO3's syntax ("1,000-5,000" is "1000-5000", "1000+" is ">999"); "" for
/// nothing typed; null when it isn't a number or range.
#[frb(sync)]
pub fn number_range(text: String) -> Option<String> {
    source::number_range(&text)
}

/// A typed time range for "Date updated" in AO3's syntax ("< 2 weeks" newer, "> 1 year ago" older,
/// "1-2 years"); "" for nothing typed; null when AO3 wouldn't understand it.
#[frb(sync)]
pub fn date_range(text: String) -> Option<String> {
    source::date_range(&text)
}

/// What is sent when searching the sites with these names at once: everything for AO3 alone,
/// only the filters every site applies otherwise. Keep the full query for later; count active
/// filters on this one.
#[frb(sync)]
pub fn search_for_sites(query: SearchQuery, sites: Vec<String>) -> Result<SearchQuery> {
    let sites = sites.iter().map(|s| site_named(s)).collect::<Result<Vec<_>>>()?;
    Ok(from_search(to_search(query).for_sites(&sites)))
}

/// Nothing to search for: no words, title, creators or tags, and no filter (AO3 searches on
/// filters alone; Wattpad finds nothing without words).
#[frb(sync)]
pub fn search_is_empty(query: SearchQuery) -> bool {
    to_search(query).is_empty()
}

fn site_named(name: &str) -> Result<source::SearchSite> {
    source::SearchSite::ALL.into_iter().find(|s| s.name() == name).with_context(|| format!("unknown site {name}"))
}

fn to_search(q: SearchQuery) -> source::Search {
    let SearchQuery { words, title, creators, fandom, relationship, characters, tags, rating, complete, single_chapter, warnings, categories, sort, sort_direction, exclude, language, length, crossover, hide_authors, hide_words, hits, kudos, comments, bookmarks, updated } = q;
    source::Search { words, title, creators, fandom, relationship, characters, tags, rating, complete, single_chapter, warnings, categories, sort, sort_direction, exclude, language, length, crossover, hide_authors, hide_words, hits, kudos, comments, bookmarks, updated }
}

fn from_search(q: source::Search) -> SearchQuery {
    let source::Search { words, title, creators, fandom, relationship, characters, tags, rating, complete, single_chapter, warnings, categories, sort, sort_direction, exclude, language, length, crossover, hide_authors, hide_words, hits, kudos, comments, bookmarks, updated } = q;
    SearchQuery { words, title, creators, fandom, relationship, characters, tags, rating, complete, single_chapter, warnings, categories, sort, sort_direction, exclude, language, length, crossover, hide_authors, hide_words, hits, kudos, comments, bookmarks, updated }
}

/// One page (1-based) of results from the site with this name.
pub fn search_site(site: String, query: SearchQuery, page: u32) -> Result<SearchResults> {
    let r = source::search(site_named(&site)?, &to_search(query), page, ao3_cookie().as_deref())?;
    Ok(SearchResults { works: r.works.iter().map(preview_of).collect(), total: r.total as i64, has_more: r.has_more, hidden: r.hidden as i64 })
}

/// One page (1-based) of one author's works on the site with this name, newest first. `author` is
/// one name as a result shows it (results with several list them comma-separated).
pub fn author_works(site: String, author: String, page: u32) -> Result<SearchResults> {
    let r = source::author_works(site_named(&site)?, &author, page, ao3_cookie().as_deref())?;
    Ok(SearchResults { works: r.works.iter().map(preview_of).collect(), total: r.total as i64, has_more: r.has_more, hidden: 0 })
}

// ---------- lists (AO3 collections, series, bookmarks; Wattpad reading lists) ----------

/// A list a link points to: its canonical link, site name and kind ("Collection", "Series",
/// "Bookmarks", "Reading list", "Author", "Marked for later", "History", "Subscriptions").
pub struct ListLink {
    pub url: String,
    pub site: String,
    pub kind: String,
    /// For kind "Author": the author's name as a work shows it, to open their author page.
    pub author: Option<String>,
}

fn link_of(l: &source::ListRef) -> ListLink {
    let author = match l {
        source::ListRef::Author(name) => Some(name.clone()),
        _ => None,
    };
    ListLink { url: l.url(), site: l.site().name().into(), kind: l.kind().into(), author }
}

/// The list in what was typed or pasted, if it is a list link (else None: a story link or a search).
#[frb(sync)]
pub fn as_list(text: String) -> Option<ListLink> {
    let l = source::ListRef::parse(&source::as_link(&text)?)?;
    Some(link_of(&l))
}

pub struct ListResults {
    pub name: String,
    pub owner: String,
    pub works: Vec<StoryPreview>,
    /// 0 for the user's own lists (AO3 doesn't count them).
    pub total: i64,
    pub has_more: bool,
    /// Whether the logged-in user subscribes to this series or author; null when not shown.
    pub subscribed: Option<bool>,
}

/// One page (1-based, 20 works) of the list at `url` (a `ListLink`'s or `ListHit`'s url), in its own
/// order. The user's own lists (and bookmarks while logged in) are always asked fresh, so asking
/// again refreshes them; an expired log-in is an error saying to log in again on the user's own
/// lists (their Bookmarks too), while others' bookmarks show what AO3 shows everyone.
pub fn list_works(url: String, page: u32) -> Result<ListResults> {
    let list = source::ListRef::parse(&url).context("not a list link")?;
    let user = with_lib(|lib| Ok(lib.setting("ao3_user"))).ok().flatten();
    let p = source::list_works(&list, page, ao3_cookie().as_deref(), user.as_deref())?;
    Ok(ListResults { name: p.name, owner: p.owner, works: p.page.works.iter().map(preview_of).collect(), total: p.page.total as i64, has_more: p.page.has_more, subscribed: p.subscribed })
}

/// The logged-in user's AO3 lists of works, in this order: Bookmarks (private ones too), Marked for
/// later, History, Subscriptions (works). Empty when logged out. Open one with `list_works`.
#[frb(sync)]
pub fn my_ao3_lists() -> Vec<ListLink> {
    let user = with_lib(|lib| Ok(lib.setting("ao3_user"))).ok().flatten().unwrap_or_default();
    if user.trim().is_empty() || ao3_cookie().is_none() {
        return vec![];
    }
    use source::ListRef::*;
    [Bookmarks(user.clone()), MarkedForLater(user.clone()), History(user.clone()), Subscriptions(user)]
        .into_iter()
        .map(|l| link_of(&l))
        .collect()
}

/// Which of an AO3 user's pages of lists `user_lists` reads.
pub enum UserListKind {
    /// Series they made.
    Series,
    /// Collections they own or help run.
    Collections,
    /// Series and authors the logged-in user subscribes to (their own account only).
    SubscribedSeries,
    SubscribedAuthors,
}

/// One page (1-based) of a user's series or collections, or of the series or authors the logged-in
/// user subscribes to. Subscriptions are always asked fresh and have no work counts (`works` is 0);
/// a subscribed author's `ListHit` has kind "Author" and opens with `author_profile(name)` /
/// `author_works`, or as a list with `list_works(url)`.
pub fn user_lists(user: String, kind: UserListKind, page: u32) -> Result<ListHits> {
    let kind = match kind {
        UserListKind::Series => source::UserLists::Series,
        UserListKind::Collections => source::UserLists::Collections,
        UserListKind::SubscribedSeries => source::UserLists::SubscribedSeries,
        UserListKind::SubscribedAuthors => source::UserLists::SubscribedAuthors,
    };
    let page = page.max(1);
    let (lists, more) = source::user_lists(&user, kind, page, ao3_cookie().as_deref())?;
    Ok(ListHits { lists: lists.into_iter().map(hit_of).collect(), next_page: more.then_some(page + 1) })
}

/// An AO3 author's profile (a pseud's is its user's).
pub struct AuthorProfile {
    /// Their AO3 user name.
    pub user: String,
    /// The profile's own title and bio (plain text, paragraphs separated by blank lines); empty if none.
    pub title: String,
    pub bio: String,
    /// Whether the logged-in user subscribes to them; null when logged out.
    pub subscribed: Option<bool>,
    /// Their works and their public bookmarks, for `list_works`; `works_url` is also what `ao3_subscribe` takes.
    pub works_url: String,
    pub bookmarks_url: String,
}

/// An AO3 author's profile; `author` is one name as a result shows it ("Pseud (user)" for a pseud).
pub fn author_profile(author: String) -> Result<AuthorProfile> {
    let p = source::author_profile(&author, ao3_cookie().as_deref())?;
    Ok(AuthorProfile {
        user: p.user,
        title: p.title,
        bio: p.bio,
        subscribed: p.subscribed,
        works_url: source::ListRef::Author(author.clone()).url(),
        bookmarks_url: source::ListRef::Bookmarks(author).url(),
    })
}

/// A list found by a search or on an author page.
pub struct ListHit {
    pub url: String,
    pub site: String,
    pub kind: String,
    pub name: String,
    pub owner: String,
    pub works: i64,
}

fn hit_of(l: source::ListSummary) -> ListHit {
    ListHit { url: l.list.url(), site: l.list.site().name().into(), kind: l.list.kind().into(), name: l.name, owner: l.owner, works: l.works as i64 }
}

pub struct ListHits {
    pub lists: Vec<ListHit>,
    /// The search page to go on from with Load more; None when there are no more.
    pub next_page: Option<u32>,
}

/// An AO3 collection search; empty fields mean any.
pub struct CollectionQuery {
    pub words: String,
    pub fandom: String,
    /// A value of `collection_sorts`; empty sorts by most works.
    pub sort: String,
    /// A value of `collection_challenges`.
    pub challenge: String,
    /// "true" closed, "false" open.
    pub closed: String,
    /// "true" several fandoms, "false" one.
    pub multifandom: String,
}

#[frb(sync)]
pub fn collection_sorts() -> Vec<(String, String)> {
    source::COLLECTION_SORTS.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect()
}

#[frb(sync)]
pub fn collection_challenges() -> Vec<(String, String)> {
    source::CHALLENGES.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect()
}

/// AO3 collections with works matching `query`, from search page `page` (1 to start). Asks a few
/// pages, a second apart, until it has about 20, so a load can take several seconds.
pub fn search_collections(query: CollectionQuery, page: u32) -> Result<ListHits> {
    let q = source::CollectionSearch {
        words: query.words,
        fandom: query.fandom,
        sort: query.sort,
        challenge: query.challenge,
        closed: query.closed,
        multifandom: query.multifandom,
    };
    let (lists, next_page) = source::search_collections(&q, page, ao3_cookie().as_deref())?;
    Ok(ListHits { lists: lists.into_iter().map(hit_of).collect(), next_page })
}

/// One author's own lists: their AO3 series, or Wattpad reading lists.
pub fn author_lists(site: String, author: String) -> Result<Vec<ListHit>> {
    Ok(source::author_lists(site_named(&site)?, &author, ao3_cookie().as_deref())?.into_iter().map(hit_of).collect())
}

// ---------- groups ----------

pub struct GroupEntry {
    pub id: i64,
    pub name: String,
    /// The list's link for a downloaded list; None for one the user made.
    pub source_url: Option<String>,
    /// Book ids (i32, since Dart reads 64-bit lists as BigInts).
    pub books: Vec<i32>,
}

pub fn list_groups() -> Result<Vec<GroupEntry>> {
    with_lib(|lib| Ok(lib.groups()?.into_iter().map(|g| GroupEntry { id: g.id, name: g.name, source_url: g.source_url, books: g.books.into_iter().map(|b| b as i32).collect() }).collect()))
}

/// A new group; for a downloaded list (`source_url`), the group it already has.
pub fn create_group(name: String, source_url: Option<String>) -> Result<i64> {
    with_lib(|lib| lib.create_group(&name, source_url.as_deref()))
}

pub fn rename_group(id: i64, name: String) -> Result<()> {
    with_lib(|lib| lib.rename_group(id, &name))
}

/// Deletes the group; its stories stay in the library.
pub fn delete_group(id: i64) -> Result<()> {
    with_lib(|lib| lib.delete_group(id))
}

pub fn add_to_group(group: i64, book: i64) -> Result<()> {
    with_lib(|lib| lib.add_to_group(group, book))
}

pub fn remove_from_group(group: i64, book: i64) -> Result<()> {
    with_lib(|lib| lib.remove_from_group(group, book))
}

/// The same search on the site itself, for the browser.
#[frb(sync)]
pub fn search_url(site: String, query: SearchQuery) -> Result<String> {
    Ok(site_named(&site)?.url(&to_search(query)))
}

fn tag_kind(kind: &str) -> Result<source::TagKind> {
    use source::TagKind::*;
    Ok(match kind {
        "fandom" => Fandom,
        "relationship" => Relationship,
        "character" => Character,
        "freeform" => Freeform,
        "any" => Any,
        _ => bail!("unknown tag kind {kind}"),
    })
}

/// AO3's own tag names for `term` (`kind`: "fandom", "relationship", "character", "freeform" or "any").
/// `fandoms` (comma-separated) narrows relationships and characters. Can take seconds when AO3 is busy.
pub fn suggest_tags(kind: String, term: String, fandoms: String) -> Result<Vec<String>> {
    source::suggest_tags(tag_kind(&kind)?, &term, &fandoms)
}

/// The picked fandoms' most-used tags on AO3, most first: (name, works using it).
pub struct FandomTags {
    pub relationships: Vec<(String, i64)>,
    pub characters: Vec<(String, i64)>,
    pub freeforms: Vec<(String, i64)>,
}

/// What AO3's own filters list as the top tags of `fandoms` (comma-separated). Can take seconds
/// when AO3 is busy; kept on disk, so instant the next time.
pub fn popular_tags(fandoms: String) -> Result<FandomTags> {
    let p = source::popular_tags(&fandoms, ao3_cookie().as_deref())?;
    let list = |l: Vec<(String, u64)>| l.into_iter().map(|(n, c)| (n, c as i64)).collect();
    Ok(FandomTags { relationships: list(p.relationships), characters: list(p.characters), freeforms: list(p.freeforms) })
}

/// Instant suggestions from earlier answers, to show while `suggest_tags` asks AO3.
#[frb(sync)]
pub fn known_tags(kind: String, term: String, fandoms: String) -> Result<Vec<String>> {
    Ok(source::known_tags(tag_kind(&kind)?, &term, &fandoms))
}

impl Lookup {
    #[frb(sync)]
    pub fn preview(&self) -> StoryPreview {
        preview_of(&self.info)
    }

    /// Downloads and stores the story; returns the book id.
    pub fn download(&self) -> Result<i64> {
        let inc = library::Incoming::from_info(&self.info, ao3_cookie().as_deref())?;
        with_lib(|lib| lib.add(inc))
    }
}

// ---------- Wi-Fi sync with the computer ----------

pub struct SyncReport {
    pub received: u32,
    pub sent: u32,
    pub positions: u32,
    pub removed: u32,
}

/// Syncs both ways with the computer showing `code` in Settings > Sync with your phone.
/// `address` is optional (found over Wi-Fi when empty). `keep`: "" merges both libraries,
/// "phone" or "computer" makes both match that device's library.
pub fn sync_with_computer(code: String, address: String, keep: String) -> Result<SyncReport> {
    use fander_core::sync::Mode;
    let lib = LIBRARY.get().context("library not opened")?;
    let mode = match keep.as_str() {
        "phone" => Mode::KeepThis,
        "computer" => Mode::KeepOther,
        _ => Mode::Merge,
    };
    let r = fander_core::sync::sync_with(lib, &code, Some(address.as_str()).filter(|a| !a.trim().is_empty()), mode)?;
    Ok(SyncReport { received: r.received as u32, sent: r.sent as u32, positions: r.positions as u32, removed: r.removed as u32 })
}

// ---------- reading ----------

#[frb(opaque)]
pub struct Book {
    doc: book::Document,
}

pub enum BlockKind {
    Para,
    Heading,
    Quote,
    Rule,
}

/// Half-open UTF-16 range.
pub struct Span {
    pub start: u32,
    pub end: u32,
}

pub struct StyledSpan {
    pub span: Span,
    pub bold: bool,
    pub italic: bool,
}

pub struct BlockView {
    pub kind: BlockKind,
    pub text: String,
    pub styles: Vec<StyledSpan>,
    /// Sentences worth speaking, in order (what `speak` and the highlight work on).
    pub sentences: Vec<Span>,
}

/// `title` names a plain TXT/HTML book's single chapter (the library title, not the stored file name).
pub fn open_book(path: String, title: String) -> Result<Book> {
    Ok(Book { doc: book::open_titled(&PathBuf::from(path), &title)? })
}

impl Book {
    #[frb(sync)]
    pub fn chapter_titles(&self) -> Vec<String> {
        self.doc.chapters.iter().map(|c| c.title.clone()).collect()
    }

    /// One chapter at a time, so a huge book never crosses the bridge whole. `translated` shows
    /// the finished translation (from `translate_chapter`) in place of the original.
    pub fn chapter(&self, index: u32, translated: bool) -> Vec<BlockView> {
        self.shown(index, translated).map_or_else(Vec::new, |c| c.blocks.iter().map(block_view).collect())
    }

    fn shown(&self, index: u32, translated: bool) -> Option<std::borrow::Cow<'_, book::Chapter>> {
        let c = self.doc.chapters.get(index as usize)?;
        Some(if translated { std::borrow::Cow::Owned(c.with_texts(&TRANSLATOR.blocks())) } else { std::borrow::Cow::Borrowed(c) })
    }

    /// Language the book is written in, guessed from its text ("en", "es", ...), if recognized.
    #[frb(sync)]
    pub fn language(&self) -> Option<String> {
        let sample: Vec<&str> = self.doc.chapters.iter().flat_map(|c| &c.blocks).take(200).map(|b| b.text.as_str()).collect();
        translate::detect(&sample.join(" ")).map(String::from)
    }

    /// Starts translating a chapter into `to` in the background, ahead of anything else; a
    /// cached chapter is finished at once. Returns the run id `translate_state` carries.
    #[frb(sync)]
    pub fn translate_chapter(&self, index: u32, to: String) -> i64 {
        TRANSLATOR.translate(self.texts(index as usize), &to) as i64
    }

    /// Translates the `count` chapters after `index` in the background, after the current one,
    /// so they open instantly (replaces the previous request).
    #[frb(sync)]
    pub fn translate_ahead(&self, index: u32, count: u32, to: String) {
        let chapters = (index as usize + 1..self.doc.chapters.len()).take(count as usize).map(|c| self.texts(c)).collect();
        TRANSLATOR.translate_ahead(chapters, &to);
    }

    fn texts(&self, chapter: usize) -> Vec<String> {
        self.doc.chapters.get(chapter).map_or_else(Vec::new, |c| c.blocks.iter().map(|b| b.text.clone()).collect())
    }

    /// Blocks per chapter (for "% read" across the whole book).
    #[frb(sync)]
    pub fn block_counts(&self) -> Vec<u32> {
        self.doc.chapters.iter().map(|c| c.blocks.len() as u32).collect()
    }

    /// What to speak from the sentence at UTF-16 offset `from` of `block` to the chapter's end,
    /// as the desktop does: rules skipped, a short first clause and long sentences cut into even slices.
    #[frb(sync)]
    pub fn narration(&self, chapter: u32, block: u32, from: u32, translated: bool) -> Vec<NarrationItem> {
        let Some(ch) = self.shown(chapter, translated) else { return vec![] };
        let block = block as usize;
        let mut out = vec![];
        for (bi, b) in ch.blocks.iter().enumerate().skip(block) {
            if b.kind == book::BlockKind::Rule {
                continue;
            }
            let from = if bi == block { byte_at_utf16(&b.text, from as usize) } else { 0 };
            for s in b.sentences().into_iter().filter(|s| bi > block || s.end > from) {
                let pieces: Vec<_> = tts::speech_pieces(&b.text[s.clone()], out.is_empty()).into_iter().map(|r| s.start + r.start..s.start + r.end).collect();
                for p in pieces {
                    out.push(NarrationItem {
                        block: bi as u32,
                        span: Span { start: utf16_at(&b.text, p.start), end: utf16_at(&b.text, p.end) },
                        text: b.text[p].replace('\n', " "),
                    });
                }
            }
        }
        out
    }
}

/// One spoken piece: where it is on the page and what the voice says.
pub struct NarrationItem {
    pub block: u32,
    pub span: Span,
    pub text: String,
}

fn block_view(b: &book::Block) -> BlockView {
    let span = |r: &std::ops::Range<usize>| Span { start: utf16_at(&b.text, r.start), end: utf16_at(&b.text, r.end) };
    BlockView {
        kind: match b.kind {
            book::BlockKind::Para => BlockKind::Para,
            book::BlockKind::Heading => BlockKind::Heading,
            book::BlockKind::Quote => BlockKind::Quote,
            book::BlockKind::Rule => BlockKind::Rule,
        },
        styles: b.styles.iter().map(|(r, s)| StyledSpan { span: span(r), bold: s.bold, italic: s.italic }).collect(),
        sentences: b.sentences().iter().map(span).collect(),
        text: b.text.clone(),
    }
}

/// UTF-16 offset of byte offset `byte` in `text`.
fn utf16_at(text: &str, byte: usize) -> u32 {
    text[..byte].encode_utf16().count() as u32
}

/// Byte offset of UTF-16 offset `unit` in `text` (clamped to the end).
fn byte_at_utf16(text: &str, unit: usize) -> usize {
    let mut n = 0;
    for (i, c) in text.char_indices() {
        if n >= unit {
            return i;
        }
        n += c.len_utf16();
    }
    text.len()
}

// ---------- read-aloud ----------

pub struct Voice {
    pub id: i32,
    pub name: String,
    pub description: String,
}

#[frb(sync)]
pub fn voices() -> Vec<Voice> {
    (0..tts::VOICES.len() as i32)
        .map(|id| {
            let (name, description) = tts::voice_label(id);
            Voice { id, name, description: description.into() }
        })
        .collect()
}

/// Voices rated best for long-form narration (listed first in the picker).
#[frb(sync)]
pub fn recommended_voices() -> Vec<i32> {
    tts::RECOMMENDED.to_vec()
}

#[frb(sync)]
pub fn voice_model_installed() -> bool {
    tts::model_installed()
}

/// Bytes the installed voice model uses (0 if not installed).
#[frb(sync)]
pub fn voice_model_size() -> i64 {
    tts::model_size() as i64
}

/// Deletes the voice model (Settings > Remove); read-aloud downloads it again when next used.
pub fn remove_voice_model() -> Result<()> {
    SPEAKER.stop();
    tts::remove_model()
}

// ---------- languages & translation ----------

pub struct Language {
    pub code: String,
    /// The language's own name for itself.
    pub name: String,
}

#[frb(sync)]
pub fn languages() -> Vec<Language> {
    translate::LANGS.iter().map(|l| Language { code: l.code.into(), name: l.name.into() }).collect()
}

/// ISO 639-1 code of the language a voice speaks.
#[frb(sync)]
pub fn voice_language(voice: i32) -> String {
    tts::voice_language(voice).into()
}

/// The voice to read `lang` with: `preferred` if it speaks it, else that language's default voice.
#[frb(sync)]
pub fn voice_for(lang: String, preferred: i32) -> i32 {
    translate::voice_for(&lang, preferred)
}

#[frb(sync)]
pub fn can_translate(from: String, to: String) -> bool {
    translate::can_translate(&from, &to)
}

#[frb(sync)]
pub fn translation_installed(lang: String) -> bool {
    translate::model_installed(&lang)
}

/// Bytes the model translating into `lang` uses (0 if not installed).
#[frb(sync)]
pub fn translation_size(lang: String) -> i64 {
    translate::model_size(&lang) as i64
}

/// Download size of one translation model, in MB.
#[frb(sync)]
pub fn translation_model_mb() -> i64 {
    translate::MODEL_MB as i64
}

/// Downloads the model translating into `lang` (~300 MB), reporting progress on `sink`.
pub fn install_translation(lang: String, sink: StreamSink<DownloadProgress>) -> Result<()> {
    translate::install_model(&lang, |done, total| {
        let _ = sink.add(DownloadProgress { done: done as i64, total: total as i64 });
    })
}

pub fn remove_translation(lang: String) -> Result<()> {
    TRANSLATOR.unload();
    translate::remove_model(&lang)
}

pub fn stop_translating() {
    TRANSLATOR.stop();
}

/// Stops and frees the translation model (call when the reader closes; ~300 MB).
pub fn release_translator() {
    TRANSLATOR.unload();
}

pub struct TranslateState {
    pub job: i64,
    /// Detected language of the chapter.
    pub from: Option<String>,
    /// Sentences translated so far, of `total` (0 while the model loads).
    pub done: u32,
    pub total: u32,
    pub finished: bool,
    pub error: Option<String>,
}

/// Polled by the reader, like `speak_state`.
#[frb(sync)]
pub fn translate_state() -> TranslateState {
    let s = TRANSLATOR.state();
    TranslateState { job: s.job as i64, from: s.from.map(String::from), done: s.done as u32, total: s.total as u32, finished: s.finished, error: s.error }
}

/// The app version (the Cargo workspace version, as desktop's Settings > About shows).
#[frb(sync)]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

/// Where the library and voices live (shown in Settings > Storage).
#[frb(sync)]
pub fn data_dir() -> String {
    paths::data_dir().to_string_lossy().into_owned()
}

pub struct DownloadProgress {
    pub done: i64,
    /// 0 if unknown.
    pub total: i64,
}

/// One-time voice model download (~130 MB), reporting progress on `sink`.
pub fn install_voice_model(sink: StreamSink<DownloadProgress>) -> Result<()> {
    tts::install_model(|done, total| {
        let _ = sink.add(DownloadProgress { done: done as i64, total: total as i64 });
    })
}

pub fn warm_up(voice: i32) {
    SPEAKER.warm_up(voice);
}

/// Replaces whatever is playing with `items`, spoken in order. Returns the run id `speak_state` carries.
pub fn speak(items: Vec<String>, voice: i32, speed: f32) -> i64 {
    SPEAKER.speak(items, voice, speed) as i64
}

pub fn set_paused(paused: bool) {
    SPEAKER.set_paused(paused);
}

pub fn stop_speaking() {
    SPEAKER.stop();
}

/// Stops and frees the voice model (call when the reader closes; ~400 MB on a phone).
pub fn release_voice() {
    SPEAKER.unload();
}

pub struct SpeakState {
    pub job: i64,
    pub playing: Option<u32>,
    pub paused: bool,
    pub finished: bool,
    pub error: Option<String>,
}

/// Polled by the UI (like the desktop) to move the sentence highlight.
#[frb(sync)]
pub fn speak_state() -> SpeakState {
    let s = SPEAKER.state();
    SpeakState { job: s.job as i64, playing: s.playing.map(|p| p as u32), paused: s.paused, finished: s.finished, error: s.error }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets() {
        let t = "é😀a";
        assert_eq!(utf16_at(t, 0), 0);
        assert_eq!(utf16_at(t, 2), 1); // é: 2 bytes, 1 unit
        assert_eq!(utf16_at(t, 6), 3); // 😀: 4 bytes, 2 units
        assert_eq!(utf16_at(t, t.len()), 4);
        for b in [0, 2, 6, t.len()] {
            assert_eq!(byte_at_utf16(t, utf16_at(t, b) as usize), b, "round trip at byte {b}");
        }
        assert_eq!(byte_at_utf16(t, 99), t.len());
    }

    #[test]
    fn narration_starts_at_the_sentence() {
        let doc = book::Document {
            chapters: vec![book::Chapter {
                title: "One".into(),
                blocks: vec![
                    book::Block { kind: book::BlockKind::Para, text: "Héllo there. Second one.".into(), styles: vec![] },
                    book::Block { kind: book::BlockKind::Rule, text: String::new(), styles: vec![] },
                    book::Block { kind: book::BlockKind::Para, text: "Next block.".into(), styles: vec![] },
                ],
            }],
            ..Default::default()
        };
        let b = Book { doc };
        let all: Vec<_> = b.narration(0, 0, 0, false).into_iter().map(|i| (i.block, i.text)).collect();
        assert_eq!(all, [(0, "Héllo there.".into()), (0, "Second one.".into()), (2, "Next block.".into())]);
        // UTF-16 offset 13 is the start of "Second" ("é" is one unit, two bytes).
        let from_second = b.narration(0, 0, 13, false);
        assert_eq!(from_second[0].text, "Second one.");
        assert_eq!((from_second[0].span.start, from_second[0].span.end), (13, 24));
    }
}

// ---------- reading stats and Rewind ----------

/// One card of Rewind / "Your reading" (see fander_core::stats::Slide).
pub struct Slide {
    pub kicker: String,
    pub big: String,
    pub caption: String,
    pub list: Vec<SlideRow>,
    pub bars: Vec<SlideBar>,
}

pub struct SlideRow {
    pub name: String,
    pub value: String,
}

pub struct SlideBar {
    pub label: String,
    pub value: f32,
}

/// Called by the reader every half minute while the user is reading.
pub fn log_reading(id: i64, seconds: i64) -> Result<()> {
    with_lib(|lib| lib.log_reading(id, seconds))
}

pub fn reading_years() -> Result<Vec<i32>> {
    with_lib(|lib| lib.reading_years())
}

/// The cards for `year`; `rewind` adds Rewind's opening and closing cards.
pub fn reading_slides(year: i32, rewind: bool) -> Result<Vec<Slide>> {
    let st = with_lib(|lib| lib.year_stats(year))?;
    Ok(fander_core::stats::slides(&st, rewind)
        .into_iter()
        .map(|s| Slide {
            kicker: s.kicker,
            big: s.big,
            caption: s.caption,
            list: s.list.into_iter().map(|(name, value)| SlideRow { name, value }).collect(),
            bars: s.bars.into_iter().map(|(label, value)| SlideBar { label, value }).collect(),
        })
        .collect())
}

/// Last year's Rewind, playable from Your reading all of January.
pub fn rewind_year() -> Result<Option<i32>> {
    with_lib(|lib| lib.rewind_year())
}

/// Last year's Rewind, to show once in January.
pub fn rewind_due() -> Result<Option<i32>> {
    with_lib(|lib| lib.rewind_due())
}

pub fn mark_rewind_seen(year: i32) -> Result<()> {
    with_lib(|lib| lib.mark_rewind_seen(year))
}

/// A generated cover's drawing and colors for a story (the art lives in the repo's covers/ folder).
pub struct CoverArtView {
    /// SVG, viewBox 0 0 170 221 (the cover above its author band), drawn in one ink; empty if none.
    pub svg: String,
    /// Hue in degrees and lightness 0..1 for the cover's two tones.
    pub hue: f32,
    pub shade: f32,
}

#[frb(sync)]
pub fn cover_art(fandom: String, title: String) -> CoverArtView {
    let a = fander_core::covers::cover_art(&fandom, &title);
    CoverArtView { svg: a.svg.to_string(), hue: a.hue, shade: a.shade }
}
