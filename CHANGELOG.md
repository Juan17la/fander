# Changelog

Each release's notes on GitHub are its section below.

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
