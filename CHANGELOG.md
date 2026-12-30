# Changelog

Each release's notes on GitHub are its section below.

## 0.8.2 (2026-12-29)

### New
- **Filter your Library**: a **Filters** button in the Library and in your groups, on the computer and the phone. Show only the stories you haven't started, are reading or finished, complete or in progress, by rating, fandom or website, with how many you have of each. Pick as many as you like and remove them one by one.
- **Sort your Library**: by recent, title, author, longest or shortest. Fander remembers the order.

### Fixed
- **No more black window on Linux without a graphics card**: on systems like Ubuntu 22.04 in a virtual machine, Fander opened but its window stayed completely black. It could also stay black until you moved or resized it.

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.8.1 (2026-12-29)

### Fixed
- **Fander starts on more Linux systems**: the AppImage now includes the keyboard library (libxkbcommon-x11) that some systems don't have, where the app closed right away. Its file name no longer says "linux": it is `fander-v0.8.1-x86_64.AppImage`.

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.8.0 (2026-12-29)

### New
- **Six styles for the whole app**: Material, Cupertino, One, Minimal, Brutalist and Romantic, in Settings > Appearance on the computer and the phone, and on first launch. Each one changes the corners, borders, shadows, fonts and colors, in light and dark. Each has ten colors of its own and remembers the ones you pick for it. Material is still the default, so nothing changes until you choose.

### Fixed
- **Two pages on the computer no longer crashes**: opening a story, or reaching the end of a chapter, with two pages side by side could close the app. The right page also no longer starts out blank.
- **Your ship of the year is a ship**: tags like Hurt/Comfort, Action/Adventure and Action & Romance no longer count as one in Your reading and Rewind. They no longer look like one on story cards either.

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.7.0 (2026-12-24)

### New
- **Your AO3 in the app**: log in with your AO3 name and password and the new **Lists** page (in the sidebar, or the bottom bar on the phone) has your bookmarks, Marked for later, History, subscriptions, collections, series and profile. Refresh a list, open it in the browser, or download all of it as a group.
- **All of AO3's filters**: search by title, author, warnings, category, rating (with Not Rated), complete or in progress, crossovers, one chapter only, date updated, kudos, hits, comments and bookmarks, in every language AO3 has and every sort order, in either direction. Type your own numbers and times, like 1000-5000 words, >500 kudos or < 2 weeks for updated in the last two weeks. They are there when AO3 is the only website you search.
- **Mark for later and Subscribe**: save an AO3 story for later or subscribe to it from its page (on the computer, from the reader too), and subscribe to authors from theirs. Press again to undo.
- **More on an AO3 author's page**: read their bio and open their bookmarks.
- **Scrollbars on the computer**: every page that scrolls has one you can see, drag or click.

### Better
- **Search starts with AO3 only.** Turn Wattpad on when you want it; if you already chose your websites, your choice stays. With Wattpad on, only the filters that work on both sites show, and **Only AO3** brings the rest back as you left them.
- **Search with filters alone**, without typing any words.
- **Find a language by its English name**: typing "Dutch" finds Nederlands.
- **What you just imported or added is at the top of the Library.** Unread stories that arrive by Wi-Fi sync take their place by date instead of jumping to the top.
- **Your groups moved to Lists**, and each opens as its own page with search, selection and Add stories. The Library shows all your stories.
- **Logging in or out of AO3 starts clean**: kudos, bookmarks and lists from the account you used before no longer show.
- On the phone, pasting the link of an AO3 author in Find opens their author page.

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.6.0 (2026-12-14)

### New
- **Covers that look like your fandom**: a story without a cover image gets one in its fandom's color with a drawing from it: kunai and shuriken for Naruto, a summoning circle for High School DxD, hero marks for My Hero Academia, and seventeen more fandoms. Fandoms without one get a color and pattern of their own. Anyone can add a fandom by dropping an SVG in the `covers/` folder (see `covers/README.md`); no code to change.
- **Lists and groups**: open an AO3 collection, series or bookmarks page, or a Wattpad reading list, from Find and download all of it into a group, one story at a time with a pause so the site is not hammered. Groups are also yours to make: put a story in several, filter the library by group, rename or delete one (its stories stay).
- **Author pages**: tap a writer's name on any story to see every work they have on AO3 or Wattpad, newest first.
- **Find, tidied up**: result cards are compact, with the cover, title, author, fandom, kudos, hits and last update. Filters live in a grouped sheet with the active ones shown as chips. Pick AO3's own tag names with suggestions and a fandom's popular ships, characters and tags; leave out tags, language, length and crossovers; hide authors and words. A story link pasted in the search box opens its preview right there.
- **Log in to AO3 with your name and password**: for works only members can see. Fander keeps only the session, never the password.
- **Four ways to read**: Scroll, Scroll through chapters, Pages and Two pages side by side, on the computer and on the phone and tablet (turn the phone sideways). Each page now ends on a whole line, and the right page picks up exactly where the left one ends.
- **A calmer reader**: the bars float over the text and fade after a few seconds. Read aloud is the headphones button, with a slim pill for voice, previous and next sentence, play and stop. On the phone, long-press a sentence to read from it or just it.
- **Update checks you can ask for**: Settings > About > Check for updates, on the computer and the phone. Both look again by themselves, every 12 hours.

### Better
- **A new look on the computer**: the same reader, Find and AO3 account page as the phone, Settings in tabs, and a sidebar that shrinks to icons in a narrow window.
- **Tablets and big screens**: a side rail instead of the bottom bar, a library you can see as a list, and full details for every story, also for search results.
- **Story updates say what came in**: "2 new chapters" or "no new chapters". A story you had finished shows its new chapters as unread and comes back to Continue reading. AO3 updates get a fresh copy straight away instead of one cached from minutes before.
- **Read aloud keeps "Mr. Smith" and “Really?” she asked. whole**: abbreviations and dialogue tags no longer split a sentence.
- **Importing is more forgiving**: text files with any line endings, EPUBs with relative paths or a contents page, Markdown, tables and poems. Importing the same file twice keeps one story.
- **Library search matches every word** in any order across title, author, tags, fandoms and summary.
- Deleting a story that is still updating keeps it deleted. A story whose file is gone says so and suggests downloading it again. Deleting a group asks first on the phone.
- A story with no text says so, and summaries no longer overlap the tags.
- Fander is now released under the MIT license.

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.5.0 (2026-12-11)

### New
- **Fander tells you when there is a new version**: on start it asks GitHub for the latest release and, when yours is older, shows an **Update** button that opens the download page. It never downloads or installs anything by itself.
- **More keyboard shortcuts in text boxes** (desktop): jump, select or delete a whole word with Ctrl (Option on Mac) and the arrows, Backspace or Delete; select to the start or end with Shift+Home and Shift+End.

### Better
- **Back no longer closes the app from another tab** (phone): from Add story, Find, Activity or Settings it returns to your Library first.

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.4.0 (2026-12-10)

### New
- **Search several sites at once**: Find stories now looks on Archive of Our Own, SquidgeWorld and Wattpad together, and shows each site's results as soon as it answers. Choose which websites to search; the choice is remembered. FanFiction.net only allows searching in a browser, so Fander opens its search there with your words filled in.
- **Search by relationship and by character**: look for a ship or a person, next to words, fandom, tags, rating, complete only and order.
- **Stories from Wattpad and SquidgeWorld**: paste their links in Add story, or add them straight from search.

### Better
- **AO3 is much faster**: searches that took up to a minute now usually take about a second, and adding a story needs one request instead of three. Fander now tells AO3 its real name; posing as a browser had put it in AO3's slow queue for suspected bots.
- Repeating a search, or saving a story you just looked up, is instant.
- The [website](https://juan17la.github.io/fander/) is new: voice samples you can play, steps for opening Fander the first time on each system, and download buttons that always point at the latest version.

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.3.0 (2026-12-09)

### New
- **Find stories**: search Archive of Our Own from inside the app by words, fandom and tags, with rating, complete-only and sort filters. Add a result to your library with one tap; it downloads in the background like any other story. (FanFiction.net blocks in-app search, so for it you still paste a link.)
- **Wi-Fi sync between computer and phone**: on the computer, Settings > Sync with your phone > Start shows a code; enter it on the phone in Settings > Sync with computer. Stories, reading positions and deletions go both ways over your own Wi-Fi: no cloud, no account, nothing downloaded again. Choose whether stories only one device has are copied to both, or whether one device's library replaces the other's.
- **Your reading and Rewind**: the app counts the time you spend reading each story (while you scroll or listen; it stops after 5 idle minutes). **Your reading** (desktop sidebar; phone: top of Library) shows your time, top stories, fandoms, ships, tags and authors, when you read, your longest streak and stories finished. Every January, **Rewind** replays last year one card at a time. Reading time syncs between your devices too.

### Better
- **More reliable downloads**: dropped connections, timeouts and AO3's frequent gateway errors (502/504/525) are retried automatically, and one connection is reused between looking a story up and downloading it. When AO3 limits requests, the app says so plainly instead of showing "HTTP 429".

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.2.0 (2026-12-08)

### New
- **Select several stories** in the library and update or delete them all at once (desktop: **Select** button; phone: long-press a cover).
- **Activity page**: downloads run in the background, several at a time. Paste the next link while the last one is still downloading, then follow them all on Activity, with **Read** when done and **Retry** if one fails. Story updates show up there too.
- **Story details page**: the full summary, every tag, rating, fandoms, word and chapter counts and how far you've read, with Read, Check for new chapters and Delete (desktop: the ⓘ button on a cover).

### Better
- **Read-aloud scrolling**: the view follows the voice a screen at a time, and stops following if you scroll away to read elsewhere.

### Fixed
- Deleting a story no longer opens it, and the confirmation now matches the rest of the app (also for removing voices and translations).

### Downloads
Windows (.exe), macOS (universal .dmg), Linux (AppImage) and Android (arm64 .apk).

## 0.1.2 (2026-12-07)

### Fixed
- Read-aloud no longer stalls at commas: speech is generated in parallel pieces.
- Desktop draws its own titlebar on GNOME Wayland, which showed none.
- macOS .dmg builds reliably.

## 0.1.1 (2026-12-06)

- Release builds now include a macOS .dmg and a Linux AppImage.

## 0.1.0 (2026-12-06)

- First release: library with generated covers, downloads from AO3, FanFiction.net and more, comfortable reader, offline read-aloud voices and offline translation.
