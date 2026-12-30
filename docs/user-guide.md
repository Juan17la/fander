# Using Fander

## Installing

Get the file for your system from the [website](https://juan17la.github.io/fander/#download). Fander is not
code-signed yet, so each system asks once whether you trust it:

- **Windows**: open the .exe (there is no installer). If Windows says it protected your PC, choose **More info**, then **Run anyway**.
- **macOS**: open the .dmg and drag Fander to Applications. If macOS stops it, go to **System Settings > Privacy & Security** and choose **Open Anyway**.
- **Linux**: make the AppImage executable (`chmod +x fander-*.AppImage`) and run it.
- **Android**: open the .apk and, when asked, allow your browser or file manager to install apps. Needs Android 8.0 or newer.

## Everything in the app

- **First launch** walks you through your name, style and accent colors, reading preferences, your languages and the one-time voice download (~130 MB).
- **Library**: every story you have, as generated covers or a list, with fandom, tags, status and % read; "Continue reading" at the top; search by title, author, tag or fandom. **Filters** narrows it by what you have: not started, reading or finished, status, rating, fandom and website, each with how many stories it has. Several choices of one kind show stories with any of them; different kinds combine. The ones in use show as chips you can remove, and **Clear all** empties them. It also sorts by recent, title, author, longest or shortest, and remembers the order. Groups have the same filters. A story you just imported or added is at the top. Hover a cover to see its details (full summary and tags), update it or delete it. **Select** picks several stories to update, delete or add to a group at once.
- **Find stories**: search, or add a story by its link. Paste an AO3, SquidgeWorld, Wattpad or FanFiction.net (or any other FicHub-supported) link into the search box (or press **Paste**; on the phone, share the link to Fander), check the preview (summary, tags, words, chapters, status, kudos or votes), then **Download to library**. Downloads run in the background, several at a time: keep adding links and follow them on the **Activity** page. Re-downloading a story already in the library updates it and keeps your place.
  Anything else in the box is a search. Only Archive of Our Own is on at first; turn **Wattpad** on to search both, and Fander remembers your choice. Results show kudos and hits (votes and reads on Wattpad) and the last update; **Add** puts one in your library. FanFiction.net doesn't allow apps to search: add its stories by pasting the link.
  For fandoms, relationships, characters and tags, start typing and pick one of AO3's own tag names: AO3 only finds every work under the exact name, so a typed "Harry Potter x Draco Malfoy" would find 5 works where the tag *Draco Malfoy/Harry Potter* has over 78,000. With a fandom picked, relationships and characters come from that fandom, and under the empty boxes Fander shows the fandom's most popular relationships, characters and tags on AO3 with how many works use each; tap one to pick it. If AO3's suggestions miss a tag you know exists, choose **Use "…" as typed**.
- **Filters**: the **Filters** button opens them all; the ones in use show as chips you can remove, and **Clear all** empties them. You can search with filters alone, without typing any words.
  With AO3 as the only website you get AO3's own filters:
  - *What to find*: fandom, relationship, characters, tags, title and author.
  - *Narrow down*: rating, warnings, category, status (complete or in progress), crossovers, one chapter only, length, language (any language AO3 has, found by its own name or its English one), date updated, and under **Popularity** kudos, hits, comments and bookmarks.
  - *Sort by*: any of AO3's orders, ascending or descending.
  - *Hide*: tags to leave out, and authors and words whose stories you never want to see (remembered between runs).

  With **Wattpad** on, only what works on both stays: fandom, relationship, characters and tags, rating, status, the set lengths, the common languages, five sort orders and the Hide boxes. What you had set for AO3 alone is kept, not used, and comes back when AO3 is alone again (**Only AO3** does that in one tap).
  Wattpad has a single search box: Fander asks it with the plain fandom and one name per character ("kakashi iruka"), as stories there are written. It only knows mature or not, shows English stories unless you pick a language, and can't sort, so its results are sorted among those loaded. What it can't filter, and the hidden authors and words, are applied to the results as they arrive, and a line says how many were hidden.
  **Typing your own numbers and times**: length and the Popularity boxes take `1000-5000`, `>1000`, `<500` or `1000+`; *Updated* takes things like `2 weeks`, `< 1 month` or `> 1 year ago`. A box Fander can't read says so.
- **Reader**: font, size, line spacing, width, page color and layout (Aa button): **Scroll**, **Scroll through chapters**, **Pages**, or **Two pages** side by side (on a wide window, a tablet, or a phone turned sideways). Pages end on a whole line, and the right page continues where the left one ends. The bars float over the text and fade after a few seconds; tap or move the mouse to bring them back. Contents panel for chapters.
  Read aloud (headphones button): a slim bar with the voice, previous/next sentence, play/pause, stop and speed; pressed again, the headphones open the voices and **Turn off**. Long-press a sentence on the phone to read from it or just it.
  **Translate** (文A button): shows the chapter in one of your languages, translated offline. A dialog shows progress
  until the whole chapter is ready (~15 s for a 400-sentence chapter on a desktop) and lets you translate the next
  chapters ahead in the background (Off / Next / Next 3 / Next 10), so they open instantly. Finished chapters are cached.
- **Languages** (English, Español, Português, Français): pick yours in onboarding or Settings. Voices for all of them
  come with the voice pack; each language's translation model (Opus-MT, ~300 MB) is downloaded only if you want it.
  Into Spanish/Portuguese/French translates English stories; into English translates Spanish, Portuguese and French ones.
  Double-click a sentence to read from there. Keys: `Space` play/pause, `←`/`→` chapter (page in Pages layout), `PgUp`/`PgDn` page, `Esc` close.
  Media keys, headset buttons and the system's media controls (MPRIS on Linux, SMTC on Windows) play, pause, skip sentences and stop.
- **Sync with your phone**: on the computer, Settings > Sync with your phone > **Start** shows a code; on the phone, enter it in Settings > Sync with computer. Both need to be on the same Wi-Fi. Stories, reading positions and deletions go both ways, or pick one device whose library replaces the other's.
- **Your reading**: time spent per story, top fandoms, ships, tags and authors, when you read, your longest streak and finished stories. Every January, **Rewind** replays the year.
- **Updates**: on start and every 12 hours, Fander asks GitHub for the latest release (on the phone, when you come back to the app). If yours is older, an **Update** button opens the download page; install the new file over the old one and your library stays. **Settings > About > Check for updates** asks right away.
- **New chapters**: open a story and press **Update**, or **Select** several and choose **Check for new chapters**. Fander says how many came in (or none), keeps your place, and a story you had finished returns to Continue reading.
- **Lists** (in the sidebar, or the bottom bar on the phone):
  - *Your AO3*: Bookmarks, Marked for later, History, Subscriptions (stories, series and authors), Collections, Series and your profile. It needs you logged in with your AO3 name and password (see Settings); a pasted cookie isn't enough here. AO3 keeps History and Marked for later only while history is turned on in your AO3 preferences.
  - *Your groups*: your own shelves. Make, rename or delete them here (a story can be in several, and deleting a group keeps its stories); open one to see its stories and add more. You can also use **Add to group** from a story or a selection in the Library.
  - *More lists*: search AO3 collections. For a series, someone's bookmarks or a Wattpad reading list, paste its link in Find stories.

  On a list, **Download all as a group** fetches the stories one at a time with a pause (it asks first for long lists).
- **Mark for later and Subscribe**: on an AO3 story's page (and in the reader's top bar on the computer), when you're logged in. Press again to undo. AO3 emails you when something you subscribe to is updated.
- **Author pages**: tap a writer's name on a story to see every work they have on AO3 or Wattpad. An AO3 author's page also shows their bio, their bookmarks and **Subscribe**.
- **Scrollbars** (computer): drag the bar or click its track. In the reader's scroll layouts it shows together with the other bars.
- **Covers**: a story without a cover image gets one in its fandom's colors with a drawing from it. To add a fandom, see [covers/README.md](../covers/README.md).
- **Settings**: style (Material, Cupertino, One, Minimal, Brutalist or Romantic: shapes, fonts and colors of the whole app), theme (System/Light/Dark), primary and secondary colors (presets for each style, or hex; each style remembers its own), reduce motion, reading defaults, languages and translations, voices, AO3 account (log in with your AO3 user name or email and password so searches and downloads also find works AO3 shows only to members; the password goes only to AO3 and isn't kept, only the session is, and Log out forgets it; if logging in doesn't work, paste your browser's `_otwarchive_session` cookie instead), data folder. Find also offers the log-in while you're logged out, and so does Lists.

Data lives in `~/.local/share/fander` (Linux) or `%APPDATA%\fander` (Windows); `FANDER_DATA_DIR` overrides it.

