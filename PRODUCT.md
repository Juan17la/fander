# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

<!-- Fander is a native desktop app (Rust + GPUI) on Windows, Linux and macOS, with an Android app (Flutter) on the same Rust core. "web" is recorded because the owner chose one custom design language on every platform instead of following each OS's conventions. -->

## Users

Fanfiction readers in the owner's circle of friends and fanfic community. They read long, multi-chapter works (often hundreds of thousands of words) from Archive of Our Own and FanFiction.net, frequently at night and for hours at a time, and like to listen to stories read aloud.

## Product Purpose

A light, local-first fanfiction and ebook reader. Users paste a story link, check the story's details, and get it straight into their library without visiting a third-party converter. They then read it in a comfortable reader or have it read aloud by natural-sounding offline voices. Success: going from a link to reading or listening in under a minute, and coming back night after night to pick up exactly where they left off.

## Positioning

Everything happens on the user's own machine: downloads use their own connection and AO3 session, the library and progress live in a local file, and the read-aloud voices are neural models running offline. There is no account, no server and no subscription.

## Operating Context

- Adding stories: an AO3, SquidgeWorld or Wattpad link (straight from the site), or a FanFiction.net or other site link resolved through the public FicHub service. Re-downloading a story updates it in place and keeps the reading position.
- Importing EPUB, HTML and TXT files the user already has.
- Reading sessions: long, often in the dark, with the read-aloud voice following along sentence by sentence and continuing into the next chapter.
- Optional AO3 session cookie for works restricted to logged-in users.

## Capabilities and Constraints

- No backend of any kind. All state is local: SQLite library plus book files in the user data folder.
- Read-aloud: Kokoro-82M (54 voices, 9 languages) through sherpa-onnx, downloaded once (~130 MB). It must work fully offline after that.
- Windows, Linux, macOS and Android (8.0+), sharing one Rust core. No iPhone or iPad version.
- Search inside the app: Archive of Our Own (on by default) and Wattpad (when turned on). FanFiction.net blocks apps, so its search opens in the browser.
- Library and reading position sync between computer and phone over the user's own Wi-Fi, without an account.
- The app must stay light: small install, fast startup, very large books open instantly.
- Undecided: PDF support.

## Brand Commitments

- Name: Fander.
- Visual direction set by the owner (binding):
  - A Material-leaning interface with both light and dark themes.
  - Pastel colors.
  - User-customizable primary and secondary colors.
  - A modern UI font.
  - An icon set that is neither Lucide nor Google's Material icons.

## Evidence on Hand

- A working desktop app and core library in this repo (`crates/core`, `crates/desktop`).
- No logo, testimonials or user data. Do not fabricate them.

## Product Principles

1. Local first: nothing leaves the machine except the story download itself.
2. Link to reading in seconds: every extra step between pasting a link and reading is a cost.
3. Built for long nights: comfort over a long session beats visual drama.
4. The voice is a first-class reader, not an add-on: the user can steer it by hand (where to start, which voice, how fast).
5. Never lose the user's place.

## Accessibility & Inclusion

- Long night-time sessions: low glare in dark mode, no harsh pure-white-on-black text in reading surfaces, controllable font size, line spacing and page color.
