# AO3-first plan

Readers asked for Fander to stand in for AO3's own pages. Decided 2026-12-23:

- **Imports show first.** A story just imported or added is at the top of the Library.
- **Desktop scrollbars.** Every page that scrolls up and down has a bar to see and drag.
- **AO3 is the default search.** Only AO3 is on until the user turns Wattpad on. A choice already saved stays.
- **All of AO3's filters** when AO3 is the only site chosen. With Wattpad also on, only the filters that work on both show, with one line saying that searching AO3 alone brings the rest back. AO3-only values set earlier are kept but not sent, and don't count as active.
- **Lists get their own place** in the sidebar and the bottom bar. The Library shows every story; bookmarks, lists and groups live in Lists.

## Filters (names from the form at /works/search, read 2026-12-23)

`work_search[...]`: query, title, creators, revised_at, complete (""/T/F), crossover (""/T/F), single_chapter (0/1), word_count, language_id, fandom_names, rating_ids, archive_warning_ids[] (14 Chose Not To Warn, 16 No Warnings Apply, 17 Graphic Violence, 18 Major Character Death, 19 Rape/Non-Con, 20 Underage Sex), category_ids[] (116 F/F, 22 F/M, 21 Gen, 23 M/M, 2246 Multi, 24 Other), character_names, relationship_names, freeform_names, hits, kudos_count, comments_count, bookmarks_count, sort_column (_score, authors_to_sort_on, title_to_sort_on, created_at, revised_at, word_count, hits, kudos_count, comments_count, bookmarks_count), sort_direction (asc/desc).
Ratings: 9 Not Rated, 10 General, 11 Teen, 12 Mature, 13 Explicit. Number boxes take AO3's ranges: `>1000`, `<500`, `100-2000`. Dates take `< 2 weeks`, `> 1 year ago`. `other_tag_names` and `excluded_tag_names` are not on the form but already work in the app.

## Lists page

1. **Your AO3** (logged in): Bookmarks, Marked for later, History, Subscriptions, Collections, Series, and the user's own profile. Logged out: one card saying what logging in brings, with Log in.
2. **Your groups**: the groups made in the app, New group, rename and delete. Opening one shows its stories, and Back returns to Lists.
3. **More lists**: search AO3 collections, or paste a list's link (Find's existing Lists mode).

The Library loses its row of group chips. "Add to group" on a story and in the selection bar stays.

## Stories and profiles

- A story's AO3 actions gain **Mark for later** and **Subscribe**, next to kudos and bookmark.
- An author's page gains their bio, their public bookmarks and **Subscribe**.

## Order of work

1. Core and bridge (`crates/core`, `crates/ffi`), import order, scrollbars.
2. Filters on desktop and on mobile; Lists on desktop and on mobile.
3. Review, then user guide, DESIGN.md and changelog.
