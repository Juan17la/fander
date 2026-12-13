# Lists and groups plan

User decisions (2026-12-13):
- Lists: AO3 collections, AO3 series, AO3 user bookmarks and Wattpad reading lists.
- Finding them: paste a link in Find, an author's series or reading lists on their author page, and a Lists search (AO3 collections; Wattpad has no list search).
- Groups: people make their own; a story can be in several groups; a story is never downloaded twice (one copy, many groups).

## Core (crates/core)
- `source::ListRef` holds Collection(name), Series(id), Bookmarks(user) or Wattpad(id). `ListRef::parse(url)`, `url()` (the canonical link, kept as the group's source), `site()` and `kind()`.
- `list_works(list, page, cookie) -> ListPage { name, owner, page: SearchPage }`, 20 a page. AO3 pages parse like search: `li.work.blurb` plus `li.bookmark.blurb`, and bookmarked series are skipped. Wattpad uses `api/v3/lists/<id>/stories`, plus `api/v3/lists/<id>` for the name.
- `search_collections(words, page)`: AO3 `/collections?collection_search[title]=`, with collections that have no works left out.
- `author_lists(site, author)`: AO3 `/users/<u>/series`, Wattpad `api/v3/users/<u>/lists`.
- `Library` groups: tables `groups(id, name, source_url)` and `group_books(group_id, book_id)`. `groups()`, `create_group(name, source_url)` (a list already downloaded reuses its group), `rename_group`, `delete_group` (stories stay), `add_to_group`, `remove_from_group`. Deleting a book drops its memberships.

## Download all
- Runs in the app, one story at a time, with a pause between stories (AO3 3 s, Wattpad 1 s). It fetches the list page by page as it goes. Stories already in the library are only added to the group.
- More than 15 stories: ask first, with the count and a time estimate. It can be stopped, and stories already downloaded stay.

## Apps (mobile first, then desktop)
- List page: name, kind, owner, count, result cards with Load more, "Download all as a group" with progress and Stop.
- Find: a list link opens the list page; a "Lists" search for AO3 collections.
- Author page: the writer's series (AO3) or reading lists (Wattpad).
- Library: group chips to filter (All, then each group); create, rename and delete groups; "Add to group" on a story (details page; desktop also the selection bar).

## Not in this pass
- Wi-Fi sync of groups (books sync; group membership stays on each device).
