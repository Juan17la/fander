# UI refresh plan

Layout only: search behaviour, sites, sorts and filter logic stay as they are. Mobile first (checked on the S25), then desktop parity in a second pass. Branch: `feature/ui-refresh` off `develop`. Stays inside DESIGN.md (Figtree + PT Serif, tonal pills, Phosphor icons, no new colours). Critique this answers: `.impeccable/critique/2026-12-13T16-00-03Z__apps-mobile-lib-pages-find-dart.md` (26/40).

## 1. Reader (`apps/mobile/lib/pages/reader.dart`)
- Top row: back · previous · next · contents · read aloud (headphones, fill icon while on) · translate · text. No titles in it.
- Second strip under it, always visible: story title (PT Serif, one line), "Chapter 3 of 17 · 27%" and a thin progress line. It replaces the bottom bar's information.
- The bottom bar (`_playerBar`) is removed. Nothing is pinned to the bottom while reading.
- Read aloud on: one small round play/pause button floats in a bottom corner (it shows preparing, playing and paused). Voice, speed, previous/next sentence and stop live in a sheet opened from the headphones icon. Off: no floating button.
- The headphones toggle behaves as the bar's button does today: on for this visit, warming the voice up.

## 2. Search result card (search results only; the Library list keeps `StoryCard` as it is)
1. Cover at about 80dp; beside it the title (serif, two lines max) and "by author" under it.
2. Fandom.
3. Badges, one pill family: AO3 / Wattpad · Complete / In progress · General / Teen / Mature / Explicit / Not rated.
4. Tags in one horizontal swipe row, relationships first. No wrapping box, no "+N more".
5. Summary, 3 lines.
6. Stats row, larger than now, icon + value: words · chapters · kudos/votes · hits/reads · updated. Wraps between items, never mid-item.
- The add button stays under the card.
- Site chips on Find read "AO3 · 9.2k".

## 3. Filters (`find.dart`)
- Find shows the search box, site chips and a "Filters" button with a count of active filters.
- Active filters show as removable chips under it.
- Everything in today's "More filters" plus fandom and relationship moves to a full-height sheet, grouped: What (fandom, relationship, characters, tags) · Narrow down (rating, sort, complete only, language, length, crossovers) · Hide (leave out, authors, words). Same controls and behaviour; the sheet ends in Search.

## 4. Author page (new)
- Tapping the author on a result card or the details page opens it. With several authors, the user first picks one.
- It shows the name, the site, a work count, and the works as result cards with Load more and the add button.
- New core fetch: AO3 `/users/<name>/works` (pseud-aware), Wattpad's user stories. It must use the same honest User-Agent and AO3 session as search.

## 5. AO3 log-in
- Its own page, reached from Settings → Accounts and from Find's "Logged out of AO3" note.
- It shows why to log in, user name and password (with a show toggle) and the privacy line.
- The session-cookie box moves under "Trouble logging in?" so it no longer sits beside the form.
- Logged in, the page shows the name and a Log out button.

## 6. Settings tabs
- Mobile: a scrollable tab strip under the title. Desktop (second pass): a vertical tab list inside Settings.
- Tabs: General (Profile, Appearance) · Reading (Reading, Languages) · Read aloud · Accounts (AO3) · Sync & storage · About.

## Then
Desktop parity pass for 1–6 (`crates/desktop/src/pages/`).
