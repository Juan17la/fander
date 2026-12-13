# Universal search plan

Goal: one search page that finds the same stories the sites themselves find, on AO3 and Wattpad, fast enough to feel instant. FanFiction.net stories are added by pasting a link.
No free-text typing for tags: the user picks real tags from suggestions.

## 1. What is wrong today (measured 2026-12-12)

Same ship, AO3, logged out:

| What the app sent | AO3 field | Works found |
|---|---|---|
| The canonical tag `Draco Malfoy/Harry Potter` (tag page) | tag listing | **78,244** |
| `Drarry` typed in Relationship | `relationship_names` | 4,440 |
| `Harry Potter x Draco Malfoy` typed in Relationship | `relationship_names` | **5** |
| `Harry Potter x Draco Malfoy` typed in Words | `query` | 1,243 |

AO3's tag fields match tag *names*. Only the canonical name pulls in every synonym and subtag. A typo or "X x Y" spelling gets almost nothing.
That explains "the site shows more results than the app", and why the results differ.

Other findings:

- **AO3 tag suggestions** (`/autocomplete/{fandom,relationship,character,freeform}?term=`) return canonical tags in 0.15 to 1.2 s. `relationship_in_fandom?fandom=…&term=` narrows to one fandom. Fandom autocomplete returned a 429 once, so cache it.
- **AO3 tag page** `/tags/<tag>/works` answered in 0.16 s. The search page with the same tag took 7.8 s or a 429. Filtered listings (`/works?tag_id=…&work_search[…]`) can also hit a 429. `get()` already retries those.
- **AO3 synonyms**: the tag page lists "Tags with the same meaning" (for example "Drarry" and "(eventual) Harry Potter/Draco Malfoy"). Use this list as the dictionary for spelling variants on the other sites.
- **Logged-in AO3** also shows restricted works. Guests never see those. With no session cookie the app always finds fewer works than a logged-in browser.
- **Wattpad** has no fandoms or ships, only lowercase tags. `#drarry` gives 5,892 works and the word `drarry` gives 19,408. Search terms are ANDed (`#drarry #fluff` gives 183). The search response also returns related tags with counts (`dracomalfoy` 6,906, `dracoxharry` 1,691…). It has `readCount`, `voteCount`, `commentCount`, `language` and the last update date, but it sorts only by relevance.
- **FanFiction.net** returns Cloudflare 403 to apps. FicHub downloads by link but has no search. Project rule: never disguise the app as a browser and never get around a bot check.
- **AO3 Savior** is a userscript that *hides* works by tag, author, title or summary words, and hides crossovers above a fandom count. It does not fetch anything. Adopt its filter ideas (section 5). It does not help fetching.

## 2. Scope

- Search sites: **AO3 and Wattpad**. FanFiction.net (Cloudflare blocks apps) and SquidgeWorld leave search: `SearchSite::FanFiction`, `SearchSite::SquidgeWorld` and their UI go away. *(Decided 2026-12-12.)*
- Pasting a link keeps working for every site the app reads today (AO3, SquidgeWorld, Wattpad, anything FicHub covers). It costs nothing to keep.
- "Add story" and "Find stories" become one page (section 6).

## 3. The universal query (core, shared by desktop and mobile)

Replace `source::Search` (comma-separated strings) with structured, serializable data. It is saved per user so the last search comes back.

```rust
pub struct Query {
    pub sites: Vec<SearchSite>,          // Ao3, Wattpad
    pub words: String,                   // free text: titles, summaries
    pub fandoms: Vec<Tag>,
    pub relationships: Vec<Tag>,
    pub characters: Vec<Tag>,
    pub tags: Vec<Tag>,                  // AO3 "freeform" / Wattpad tags
    pub exclude: Vec<Tag>,               // AO3 excluded_tag_names, Wattpad client-side
    pub rating: Option<Rating>,
    pub complete_only: bool,
    pub words_min: Option<u32>, pub words_max: Option<u32>,
    pub language: Option<String>,        // "en"
    pub crossovers: Crossovers,          // Include | Exclude | Only
    pub sort: Sort,
}

pub struct Tag {
    pub name: String,        // AO3 canonical name, the identity of the tag
    pub kind: TagKind,       // Fandom | Relationship | Character | Freeform
    pub wattpad: Vec<String>,// spelling variants for Wattpad, filled by `expand`
}

pub enum Sort { BestMatch, Popular /*kudos | votes*/, MostRead /*hits | reads*/, Updated, Newest, Longest, Comments, Bookmarks }
```

Every site gets a translator, `fn plan(&Query) -> Vec<Request>`. Filters a site can't do are applied to the results afterwards, or labelled in the UI. A filter is never dropped silently.

| Filter | AO3 | Wattpad |
|---|---|---|
| Fandom | `fandom_names` / tag page | its variants as `#tags` |
| Relationship | `relationship_names` (canonical) | variants, one request each, merged |
| Character | `character_names` | `#firstname` variants |
| Freeform tag | `other_tag_names` | `#tag` |
| Exclude tags | `excluded_tag_names` | hide matching tags afterwards |
| Rating | `rating_ids` | mature yes/no afterwards |
| Complete | `complete=T` | `filter=complete` |
| Words min/max | `words_from/to` | afterwards (length/6, rough) |
| Language | `language_id` | afterwards (`language.name`) |
| Crossovers | `crossover=F/T` | — |
| Sort | server: `kudos_count`, `hits`, `revised_at`, `created_at`, `word_count`, `comments_count`, `bookmarks_count` | relevance only; loaded pages sorted by votes, reads or date |

### Ship serialization (one ship to every site)

`fn expand(tag: &mut Tag)`, cached in SQLite (section 7):

1. Canonical name from the AO3 picker: `Draco Malfoy/Harry Potter`.
2. Synonyms from the AO3 tag page, kept when they are one word (`Drarry`), lowercased with spaces removed.
3. Generated forms: first names in both orders, `dracoxharry` and `harryxdraco`. For `&` (platonic) ships, no portmanteau.
4. Wattpad's related tags from one search on `draco harry`, keeping tags that contain both names or match step 2, ranked by count.
5. Keep the top 3 to 5 by Wattpad count. Run them as parallel Wattpad requests, merged and deduplicated by story id.


## 4. Speed

- All sites in parallel, results mixed as they arrive. This already exists (`FindState::place`, round robin with `SETTLE`).
- **AO3 fast path**: one canonical tag, default filters and a sort the tag page supports means `/tags/<tag>/works` (0.16 s). Anything else uses `/works/search`. Measure both before choosing the cutoff.
- Prefetch page 2 for each site once page 1 is on screen.
- Tag suggestions: 250 ms debounce, cached in memory per term, in SQLite per tag. Popular fandoms load from cache at startup, so the first keystroke shows something without a request.
- Keep the 10-minute page cache in `page()`. Raise it from 24 entries to about 64; Wattpad fan-out makes more requests.
- Target: first results in under 1.5 s for Wattpad, and for AO3 when it isn't rate-limiting. Show a per-site spinner and an "AO3 is busy, retrying" note instead of a frozen page.

## 5. Filters people asked for (AO3 Savior style)

- Exclude tags (AO3 does this on its side, Wattpad afterwards).
- Hide authors (afterwards, all sites; list kept in settings).
- Hide works whose summary contains words (afterwards).
- Crossovers: include, exclude, or at most N fandoms (AO3 `crossover`, plus a count afterwards).
- Language.
- "Hidden by your filters: 4" under the results, so missing works are never a mystery.

## 6. One page: "Find"

Replaces the separate "Add story" (desktop `pages/download.rs`, mobile `add_story.dart`) and "Find stories" pages.

```
[ Search stories or paste a link              ] [Search]
  AO3 ✓   Wattpad ✓                                  (site chips, remembered)

  Fandom          [ Harry Potter - J. K. Rowling × ] [+ add]
  Relationships   Popular: Draco/Harry (78k)  Hermione/Draco (45k) …   [+ search]
  Characters      [+ search]
  Tags            [+ search]      Exclude [+ search]
  Rating · Complete · Length · Language · Crossovers      (collapsed "More filters")
  Sort: Best match ▾
```

- A pasted link skips search. It shows the existing lookup preview and Add button (reuse `Lookup` and `fetch_info`). Recent downloads move to Activity, which already lists them.
- Tag fields are pickers only: suggestions come from AO3 autocomplete and the result is a chip. Typing without picking does nothing. (The free-text box stays for words.)
- After a fandom is picked, Relationships and Characters show that fandom's most-used tags with counts. Take them from the filter sidebar of the fandom's AO3 tag page, one request, cached. Searching inside the fandom uses `relationship_in_fandom` and `character_in_fandom`.
- Filters a selected site can't use get a small "AO3 only" label. With only Wattpad selected, AO3-only filters are hidden.
- Each result card shows site, kudos/votes, hits/reads, words, chapters and last update, so sorting means something on mixed lists.
- Mixed lists sorted by a stat sort the loaded results together (kudos with votes, hits with reads). AO3 sorts on its side; Wattpad's order is only as good as the pages loaded, and a one-line note under the sort says so. *(Decided.)*

## 6b. Easy AO3 log-in (decided: needed for non-technical users)

**Built (2026-12-13):** `source::ao3_login` (own cookie jar: GET `/users/login` for `form#new_user`'s `authenticity_token`, POST the form with `user[remember_me]=1`, the user name from `body.logged-in #greeting`, AO3's cookies kept without Cloudflare's). Settings keeps `ao3_cookie` and `ao3_user`; Log out clears both. Not built: a startup check that the session still works, and a WebView fallback; the paste-cookie row stays as the fallback. Not run against AO3 with real credentials by the assistant (the user tests that).

Today the user has to copy a session cookie into Settings. Replace that with a normal "Log in to AO3" form (username and password) in Settings, with a one-line hint on Find when no session is set ("Logged out: AO3 hides some works from guests. Log in").

- Core `ao3_login(user, pass)`: GET `/users/login` for the `authenticity_token` and the first cookie, then POST the form with the honest User-Agent and keep `_otwarchive_session` and `remember_user_token`. Save **only the cookie** in the existing setting. Never store the password.
- `ao3_session_ok()`: an AO3 page shows the username when the cookie works. Check it at startup and say "Log in again" when it has expired.
- "Log out" clears the cookie.
- Risk to check first: AO3 may answer the login POST with its bot page (429). If it does, mobile falls back to a visible AO3 log-in page in a WebView and reads the cookie from it, and desktop keeps the paste-cookie option as a fallback.
- The cookie already goes only to AO3 hosts (`page()`); keep it that way.

## 7. Storage

New SQLite table in the library DB, used by both apps through core:

```sql
CREATE TABLE tag_cache (
  kind TEXT, term TEXT, name TEXT, uses INTEGER, wattpad TEXT, fetched_at INTEGER,
  PRIMARY KEY (kind, name)
);
```

Suggestions older than 30 days are refreshed in the background. The saved last `Query` goes in `settings` as JSON (`serde`, already a dependency).

## 8. Phases (each one ships on its own)

1. **AO3 tag pickers** (biggest win, fixes the 5-vs-78,244 gap). **Built on `feature/ao3-tag-pickers`:** core `suggest_tags` (one try, 20 s deadline) and `known_tags` (instant matches from earlier answers), cached for 30 days in `tag_suggestions.json` in the data folder instead of a SQLite table (simpler, same effect). Wattpad gets the plain part of AO3 names (`plain_tag`). Pickers with chips on desktop and mobile; typed text that isn't picked blocks the search with a hint, unless AO3 failed, then it's used as typed. FFI: `suggest_tags`, `known_tags`. On 2026-12-12 AO3 took 8 to 50 s or sent 429 for suggestions after a day of testing, so the cache matters.
2. **Universal `Query` + translators.** AO3 fast path, Wattpad ship expansion, stats fields (`kudos`, `hits`, `votes`, `reads`, `updated`) on `StoryInfo`, `Sort`. Remove SquidgeWorld from search.
   **Built (2026-12-12), smaller than planned:** `Search` keeps its comma-separated fields (AO3 tag names never contain commas), so no new `Query` type yet; phase 5's filters will need it.
   - Search sites are AO3 and Wattpad; FanFiction.net and SquidgeWorld links still download.
   - `StoryInfo` has `likes`, `reads`, `updated`, `facts()` and `sort_key()`. `SORTS` lists Best match, Popular, Most read, Updated and Longest. Each arriving batch is sorted among itself.
   - AO3 fast path: a lone tag with no other filters uses `/tags/<tag>/works` (next link is `li.next a` there).
   - **Wattpad ships, measured:** full names lose most stories (Kakashi/Iruka: 122 vs 1,088 for "kakashi iruka"; Sasuke/Naruto: 6,159 vs 27,360). AO3 synonyms aren't needed. Wattpad gets one name per person, and which name is chosen by asking Wattpad for each combination (up to 8, in parallel, about 0.5 s, kept for the session). Single-name counts mislead ("hatake" 50,247 > "kakashi" 19,179) while whole queries don't ("naruto kakashi" 15,059 > "naruto hatake" 5,591).
3. **Merge Add story + Find** on desktop (`download.rs` into `find.rs`, one nav entry) and mobile (`add_story.dart` into `find.dart`, one tab).
   **Built (2026-12-12):** `source::as_link` tells a link from a search. Desktop: `download.rs` keeps the lookup and preview, shown on Find; `Page::Download` and its nav entry are gone. Mobile: `add_story.dart` became `link_lookup.dart` (states, preview, skeleton), shared links open Find, and the tabs are Library, Find, Activity and Settings. Recent downloads and running jobs live on Activity only.
4. **Fandom-first flow**: popular relationships and characters per fandom, per-site filter visibility.
   **Built (2026-12-12):** `source::popular_tags` reads the "Include" lists of the fandom's AO3 tag page (top 10 relationships, characters and freeforms with counts; the same page a fandom-only search loads), merges crossovers, and keeps them on disk with the suggestions. Chips under the empty boxes on both apps. Also: AO3's fandom autocomplete leaves out "Naruto" even typed exactly, so the list ends with *Use "…" as typed* when nothing matches exactly. Per-site filter visibility waits for phase 5, since every filter so far works on both sites.
   Measured on AO3: Naruto + Hatake Kakashi/Umino Iruka searched together found 5,476, the ship alone 7,752 (AO3's Naruto page counts 7,747), because a fandom filter drops works filed under related fandom tags. So AO3 gets no fandom once a relationship or character is picked (`ao3_fandoms`); the fandom still narrows suggestions, popular tags and Wattpad's words. The filtered tag listing (`/works?tag_id=…`) can't help: it ignores tag names and only takes AO3's internal ids.
5. **Savior-style exclusions**, language, word range, crossovers, "hidden by filters" count.
   **Built (2026-12-12):** `Search` grew `exclude`, `language`, `length`, `crossover`, `hide_authors`, `hide_words` (still no separate `Query` type). AO3 takes `excluded_tag_names`, `language_id`, `word_count` (range syntax) and `crossover` on `/works/search` (checked: Kakashi/Iruka without Major Character Death 7,752 to 7,468). Wattpad filters language itself (`language=<id>`; with none it returns only English); `Search::keeps` applies the rest afterwards and `SearchPage::hidden` counts them. Excluded-tag suggestions use AO3's `/autocomplete/tag` (all kinds, warnings included). Korean is labeled in English because the desktop font can't compose Hangul.
6. **Easy AO3 log-in** (section 6b).

## 9. How we know it works

- Unit tests for each translator (`Query` to URL) and for `expand` on stored HTML/JSON, next to the existing `builds_and_parses_otw_search` and `reads_wattpad_stories`.
- **Live parity test** (`#[ignore]`, like `live_search`): about 10 queries, from big ships to a rare one with about 15 works. For each, the app's AO3 total must equal the AO3 tag page's count, and the app's Wattpad total must be at least what `#tag` search gives for the top variant. It prints first-result time per site.
- Manual check on the S25 and desktop: the rare ship shows all its works.

## 10. Before starting

Base the work on `develop` at 0c911f1 (merge of feature/list-view-tablet-layout) or later. That merge rewrote Find on both platforms, and this plan builds on it:

- Results are one mixed list: `FindState.merged`, `place()` and `round_robin` with `SETTLE` in `crates/desktop/src/pages/find.rs`, mirrored in `apps/mobile/lib/pages/find.dart`. Load more asks every site that has more.
- Result cards reuse `story_card` (desktop `pages/library.rs`) and `StoryCard`/`Fic` (mobile `widgets.dart`). Stats added in phase 2 (kudos, hits, votes, reads, updated) go into those cards.
- Details: desktop `FindState.open` + `details_view`, mobile `ResultDetailsPage`/`AddButton`. The merged Find/Add page (phase 3) reuses them for pasted links.
- Relationships on cards come from `split_tags` / `Fic.splitTags`. Once results carry their tag kinds, use those instead of guessing from "A/B" shapes.
- DESIGN.md documents Story card, Details page and Find results; update it when the pickers land.
- Desktop dev hook: `FANDER_DEV_PAGE=search` / `search-open`.
