# Using Fander


- **First launch** walks you through your name, accent colors, reading style, your languages and the one-time voice download (~130 MB).
- **Library**: generated covers with fandom, tags, status and % read; "Continue reading" at the top; search by title, author, tag or fandom. Hover a cover to see its details (full summary and tags), update it or delete it. **Select** picks several stories to update or delete at once.
- **Add story**: paste an AO3 / FanFiction.net (or any FicHub-supported) link, press **Look up**, check the preview (summary, tags, words, chapters, status), then **Download to library**. Downloads run in the background, several at a time: keep adding links and follow them on the **Activity** page. Re-downloading a story already in the library updates it and keeps your place.
- **Reader**: font, size, line spacing, width, page color and **Scroll / Pages** layout (Aa button). Contents panel for chapters.
  Read-aloud bar: play/pause, previous/next sentence, voice picker (offline voices in your languages, preview each), speed.
  **Translate** (文A button): shows the chapter in one of your languages, translated offline. A dialog shows progress
  until the whole chapter is ready (~15 s for a 400-sentence chapter on a desktop) and lets you translate the next
  chapters ahead in the background (Off / Next / Next 3 / Next 10), so they open instantly. Finished chapters are cached.
- **Languages** (English, Español, Português, Français): pick yours in onboarding or Settings. Voices for all of them
  come with the voice pack; each language's translation model (Opus-MT, ~300 MB) is downloaded only if you want it.
  Into Spanish/Portuguese/French translates English stories; into English translates Spanish, Portuguese and French ones.
  Double-click a sentence to read from there. Keys: `Space` play/pause, `←`/`→` chapter (page in Pages layout), `PgUp`/`PgDn` page, `Esc` close.
  Media keys, headset buttons and the system's media controls (MPRIS on Linux, SMTC on Windows) play, pause, skip sentences and stop.
- **Settings**: theme (System/Light/Dark), pastel primary and secondary colors (presets or hex), reduce motion, reading defaults, languages and translations, voices, AO3 session (for logged-in-only works), data folder.

Data lives in `~/.local/share/fander` (Linux) or `%APPDATA%\fander` (Windows); `FANDER_DATA_DIR` overrides it.

