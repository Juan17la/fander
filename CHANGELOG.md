# Changelog

Each release's notes on GitHub are its section below.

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
This release has Windows, macOS and Linux (AppImage) builds. There is no Android APK in this release.

## 0.1.2 (2026-12-07)

### Fixed
- Read-aloud no longer stalls at commas: speech is generated in parallel pieces.
- Desktop draws its own titlebar on GNOME Wayland, which showed none.
- macOS .dmg builds reliably.

## 0.1.1 (2026-12-06)

- Release builds now include a macOS .dmg and a Linux AppImage.

## 0.1.0 (2026-12-06)

- First release: library with generated covers, downloads from AO3, FanFiction.net and more, comfortable reader, offline read-aloud voices and offline translation.
