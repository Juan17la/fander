# Changelog

Each release's notes on GitHub are its section below.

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
