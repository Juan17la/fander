---
name: Fander
description: A local-first fanfiction reader and listener in a pastel Material-style tonal world, light and dark.
colors:
  primary: "#433EAC"
  on-primary: "#FCFCFD"
  primary-container: "#D2D0FB"
  on-primary-container: "#1B194D"
  secondary: "#AB4066"
  secondary-container: "#FBD0DF"
  on-secondary-container: "#4C1A2C"
  tertiary-container: "#DAF1E8"
  on-tertiary-container: "#264036"
  danger-container: "#FBD0D0"
  on-danger-container: "#4D1919"
  bg: "#F7F7FD"
  surface: "#EDEDF8"
  surface-hi: "#E6E5F2"
  surface-top: "#DFDEED"
  border: "#D0CFDE"
  outline: "#7D7C8D"
  text: "#191825"
  muted: "#515062"
  subtle: "#858494"
  primary-dark: "#A4A1F7"
  on-primary-dark: "#191645"
  primary-container-dark: "#34325D"
  on-primary-container-dark: "#D2D0FB"
  secondary-dark: "#F6A2C0"
  secondary-container-dark: "#5C3341"
  on-secondary-container-dark: "#FBD0DF"
  tertiary-container-dark: "#3D524A"
  on-tertiary-container-dark: "#DAF1E8"
  bg-dark: "#0F0F15"
  surface-dark: "#17161F"
  surface-hi-dark: "#201F2B"
  surface-top-dark: "#2A2935"
  border-dark: "#373644"
  outline-dark: "#6F6E81"
  text-dark: "#EAEAF0"
  muted-dark: "#BCBCC8"
  page-paper: "#FCFCFD"
  page-paper-text: "#202027"
  page-night: "#141418"
  page-night-text: "#D9D9DD"
  page-sepia: "#F4ECD8"
  page-sepia-text: "#433422"
  page-black: "#000000"
  page-black-text: "#D9D6D0"
  seed-periwinkle: "#A8A4FF"
  seed-blush: "#F7A8C4"
  seed-mint: "#9FD9C2"
typography:
  display:
    fontFamily: "Figtree"
    fontSize: "34px"
    fontWeight: 700
  headline-serif:
    fontFamily: "PT Serif"
    fontSize: "28px"
    fontWeight: 700
    lineHeight: 1.15
  title:
    fontFamily: "Figtree"
    fontSize: "20px"
    fontWeight: 700
  section:
    fontFamily: "Figtree"
    fontSize: "18px"
    fontWeight: 700
  body:
    fontFamily: "Figtree"
    fontSize: "15px"
    fontWeight: 400
  label:
    fontFamily: "Figtree"
    fontSize: "14px"
    fontWeight: 600
  label-small:
    fontFamily: "Figtree"
    fontSize: "12px"
    fontWeight: 600
  reading:
    fontFamily: "PT Serif"
    fontSize: "20px"
    fontWeight: 400
    lineHeight: 1.65
rounded:
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "20px"
  2xl: "24px"
  3xl: "28px"
  full: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  2xl: "32px"
  3xl: "40px"
components:
  button-filled:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    height: "40px"
    padding: "0 20px"
  button-tonal:
    backgroundColor: "{colors.secondary-container}"
    textColor: "{colors.on-secondary-container}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    height: "40px"
    padding: "0 20px"
  button-outlined:
    textColor: "{colors.primary}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    height: "40px"
    padding: "0 20px"
  button-text:
    textColor: "{colors.primary}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    height: "40px"
    padding: "0 12px"
  fab-extended:
    backgroundColor: "{colors.primary-container}"
    textColor: "{colors.on-primary-container}"
    rounded: "{rounded.lg}"
    height: "52px"
    padding: "0 20px 0 16px"
  nav-item-selected:
    backgroundColor: "{colors.secondary-container}"
    textColor: "{colors.on-secondary-container}"
    rounded: "{rounded.full}"
    height: "48px"
    padding: "0 16px"
  nav-item:
    textColor: "{colors.muted}"
    rounded: "{rounded.full}"
    height: "48px"
    padding: "0 16px"
  input-search:
    backgroundColor: "{colors.surface-hi}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.full}"
    height: "48px"
    padding: "0 16px"
  input-outlined:
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    height: "48px"
    padding: "0 16px"
  chip:
    backgroundColor: "{colors.surface-hi}"
    textColor: "{colors.muted}"
    typography: "{typography.label-small}"
    rounded: "{rounded.sm}"
    height: "24px"
    padding: "0 10px"
  badge:
    backgroundColor: "{colors.secondary-container}"
    textColor: "{colors.on-secondary-container}"
    typography: "{typography.label-small}"
    rounded: "{rounded.full}"
    height: "24px"
    padding: "0 10px"
  card:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.xl}"
  card-hero:
    backgroundColor: "{colors.primary-container}"
    textColor: "{colors.on-primary-container}"
    rounded: "{rounded.3xl}"
    padding: "24px"
  sheet:
    backgroundColor: "{colors.surface-hi}"
    rounded: "{rounded.3xl}"
    width: "390px"
  player-bar:
    backgroundColor: "{colors.surface-hi}"
    rounded: "{rounded.3xl}"
    padding: "12px 20px"
  segmented:
    textColor: "{colors.text}"
    rounded: "{rounded.full}"
    height: "40px"
  segmented-selected:
    backgroundColor: "{colors.secondary-container}"
    textColor: "{colors.on-secondary-container}"
  switch-on:
    backgroundColor: "{colors.primary}"
    rounded: "{rounded.full}"
    width: "52px"
    height: "32px"
  switch-off:
    backgroundColor: "{colors.surface-top}"
    rounded: "{rounded.full}"
    width: "52px"
    height: "32px"
  snackbar:
    backgroundColor: "{colors.text}"
    textColor: "{colors.bg}"
    rounded: "{rounded.md}"
    padding: "12px 20px"
---

# Design System: Fander

## Overview

**Creative North Star: "The Voiced Page"**

Fander is a native Rust + GPUI desktop app, so this system lives in Rust, not CSS. Every color is a role computed at runtime in `crates/desktop/src/theme.rs` from two user-chosen pastel seeds (primary, secondary) and the light or dark theme. The hex values in the frontmatter are the resolved roles for the default seeds, periwinkle (#A8A4FF) and blush (#F7A8C4). They are representative, not fixed: any new surface must take its colors from the `Theme` roles, never from these hex literals.

The world is Material 3 in feel, desktop in layout, and pastel in temperature. Surfaces are near-neutrals carrying a whisper of the primary hue. Accents come as tonal pairs (container plus on-container) that stay soft in both themes. Forms are pills and generously rounded containers. Type is Figtree for the interface and serif faces for anything that is a story: titles on covers, the hero title, and the reading column. The interface is quiet so a page can be read, and heard, for hours at night.

The one signature is the page being voiced: the sentence being spoken carries a translucent secondary tint (32%) that steps from sentence to sentence, a live four-bar waveform moves while the voice speaks, and the brand mark is an open page whose lines leave as sound waves.

**Key Characteristics:**
- Tonal roles generated from user seeds; light and dark are first-class and contrast-tested.
- Neutrals tinted toward the primary hue; no pure gray, no pure black UI chrome.
- Pill buttons, pill navigation, pill inputs; 16 to 28 px rounded containers.
- Figtree UI, serif story titles and reading text.
- Phosphor regular icons, filled variant for selected or active.
- Short emphasized-decelerate arrivals, honoring a reduce-motion preference.

## Looks

Everything below describes **Material**, the default look. Settings > Appearance > Style switches the whole interface to one of five others: Cupertino (`apple` in code), One (`samsung` in code), Minimal, Brutalist or Romantic. A look decides corners, edges, shadows, type, neutrals and how the two seeds become accents; each look offers its own ten seeds (`swatches`) and remembers the pair picked in it. Take these from the theme, never from literals:

- Corners: `t.r(20.)` for a container that is 20 px in Material, `t.ctl()` for controls, `t.full()` for round things.
- Edges and depth: `card(t)`, `t.edge()`, `.raised(&t)`, `.outlined(&t)`.
- Type: `t.ui_font()`, `t.head_font()`, `t.title_font()`.

`Look` in `theme.rs` and in the phone's `theme.dart` must stay in step. Every look passes the same contrast test.

## Colors

A pastel tonal palette: every accent is a pair of container and on-container tones generated from a seed hue, over hue-tinted neutrals.

### Generation rules

Seeds are parsed to HSL; saturation is clamped to 0.35 to 0.85 (`s` below). Each seed yields a family (accent, on-accent, container, on-container):

- **Light:** accent at L 0.46, S `s`×0.55; container at L 0.90, S `s`; on-container at L 0.20, S `s`×0.6. On-accent is whichever of near-white (L 0.99) or deep (L 0.10) has more WCAG contrast with the accent, so bright seeds (butter, pistachio) get dark text.
- **Dark:** accent at L 0.80, S `s`; on-accent at L 0.18; container at L 0.28, S `s`×0.35; on-container at L 0.90.
- **Neutrals** use the primary hue. Light: bg L 0.98, surface 0.95, surface-hi 0.925, surface-top 0.90, border 0.84, outline 0.52, text 0.12, muted 0.35, subtle 0.55. Dark: bg 0.07, surface 0.105, surface-hi 0.145, surface-top 0.185, border 0.24, outline 0.47, text 0.93, muted 0.76, subtle 0.56. Saturation falls as lightness moves toward the middle (light bg S 0.55, dark bg S 0.18).
- **Tertiary** is a fixed mint seed (#9FD9C2) run through the same family rules; it does not follow the user seeds. **Danger** is seeded from #FF8A8A.
- A unit test asserts, for all ten swatches in both themes: text on bg at least 7:1, muted on surface at least 4.5:1, every on-color on its container at least 4.5:1, page text on page bg at least 7:1. New roles must join that test.

### Primary
- **Periwinkle Ink** (primary): filled buttons, slider fill, progress fill, switch track when on, focused input borders, the brand mark, percent-read labels.
- **Periwinkle Mist** (primary-container): the extended FAB, the reader's play button, the Continue reading hero card.

### Secondary
- **Blush** (secondary-container): selected navigation pill, tonal buttons, selected segmented segments, status badges, slider track.
- **Blush accent** (secondary): the spoken-sentence highlight, at 32% alpha over the page.

### Tertiary
- **Mint** (tertiary-container): the drawer's Offline voices card and the Complete badge.

### Neutral
- **Lilac Paper / Ink Night** (bg): window background.
- **surface / surface-hi / surface-top**: drawer and cards; inputs, sheets and player bar; hover and skeleton blocks.
- **border** (outline variant): dividers and card borders. **outline**: input borders, segmented and switch outlines.
- **text / muted / subtle**: primary text, secondary text and icons, placeholder and empty-state icons.

### Reading pages
The reading column has its own page colors: Auto (Paper in light, Night in dark), Night and Paper tinted by the primary hue, fixed Sepia (#F4ECD8 on #433422) and Black (#000000 with #D9D6D0 text). Controls drawn over the page re-base their neutrals on the page colors by RGB mixing (surface 6%, surface-hi 10%, surface-top 14%, outline 40% toward page text).

### Named Rules
**The Roles-Not-Hex Rule.** No widget names a color. Every fill and text color comes from a `Theme` role, because the seeds belong to the user. The only fixed colors are the mint tertiary seed, the Sepia and Black page themes, the danger seed and the two-tone generated covers.

**The Tonal Pair Rule.** A container is always paired with its own on-container color for text and icons; never place plain `text` on a container.

**The Tinted Neutral Rule.** Neutrals carry the primary hue. Pure black appears only when the reader picks the Black page.

## Typography

**UI Font:** Figtree (Regular, Medium, SemiBold, Bold, bundled)
**Story Font:** PT Serif for cover titles and hero/preview titles
**Reading Fonts:** PT Serif (default), Crimson Text, Atkinson Hyperlegible, Figtree, user-selectable

**Character:** a round, friendly geometric sans for every control, and a sturdy book serif wherever the content is a story. Sentence case throughout; no uppercase labels.

### Hierarchy
- **Display** (Figtree 700, 34px; 36px on onboarding, line-height 1.1): page titles such as Library.
- **Headline serif** (PT Serif 700, 28px, 1.15): the hero and download-preview story title.
- **Title** (Figtree 700, 20 to 22px): sheet titles, drawer wordmark, success messages.
- **Section** (Figtree 700, 18px): section headings such as Continue reading.
- **Body** (Figtree 400, 15px; 13 to 14px for secondary lines): card titles at 600, setting row titles at 500, descriptions in `muted`.
- **Label** (Figtree 600, 14px buttons, 13px segmented and group labels, 12px chips and badges).
- **Reading** (PT Serif 400, 20px default, 14 to 34px user range; line spacing 1.45, 1.65 or 1.9; column max 720px default).

### Named Rules
**The Two Voices Rule.** Figtree speaks for the app; a serif speaks for the story. Never set interface controls in the serif or story titles in Figtree on covers and heroes.

## Layout

A fixed 256px navigation drawer on `surface`, then a scrolling main column with 40px side and top padding and 64px bottom padding. Page sections stack with 32px gaps; the header puts the display title left and a 300px pill search, tonal Import and extended FAB right. The library grid is a wrapping row of 168px covers with 28px column and 36px row gaps. Settings rows pad 24px by 16px with 24px gaps and 1px dividers inset 24px. The reader hides the drawer: a top bar, a centered reading column (user width, 32px padding), a floating player bar (max 880px, 20px from the bottom) and a right side sheet (390px, inset 8px). Spacing follows GPUI's 4px scale (4, 8, 12, 16, 20, 24, 32, 40, 64).

The library shows either the cover grid (Gallery) or a column of story cards 12px apart (List); the choice is remembered. It shows every story until a search or filter narrows it. Find stories, Lists and the details page keep a centered column (840px on Find and Lists, 900px on details).

### Lists page
Three sections under the display title, each a Section heading over a `surface` card of rows (a 40px `secondary-container` icon tile, a 15px 600 label, an optional `muted` 13px line, a chevron; Android: `ListTile`s split by 1px dividers):
1. **Your AO3:** Bookmarks, Marked for later, History, Subscriptions, Collections, Series, Your profile. Logged out it is one card saying what logging in brings, with Log in.
2. **Your groups:** with a New group text button by the heading. A row carries Add stories, Rename and delete (Android: a "⋮" menu, also on long press).
3. **More lists:** Search AO3 collections (opens Find in its Lists mode) and a `muted` line about pasting list links.

Subscriptions is a page of three rows: Stories, Series, Authors. A list, story or author opened from Lists stacks on Lists, and Back returns there; Find keeps its own. A list that fails to load shows a `danger-container` box with Try again, plus Log in when AO3 wants the log-in again.

**Group view:** a group opens as the Library's shelf under a Back to Lists button: the group's name and story count, search, Select, Add stories, Rename and Delete group (Android: the last two sit in the app bar's options).

### Window and screen sizes
- **Desktop, 1000px and wider:** the full 256px drawer.
- **Desktop, narrower than 1000px:** the drawer shrinks to an 80px icon rail; the library header wraps under the title.
- **Android, narrower than 600dp:** a bottom navigation bar: Library, Find, Lists, Activity, Settings.
- **Android, 600dp and wider (tablets, landscape):** a navigation rail that opens into a labelled drawer from a caret at its top; it scrolls when the screen is too short. Pages keep an 840dp column.
- **Android two-page view:** in Pages mode on a landscape screen at least 840dp wide, the reader shows two pages split by a 1px `page-muted` rule at 25%. The right page continues the left one with one line repeated, and a page turn moves the whole spread.

## Elevation & Depth

Mostly tonal: depth comes from stepping neutrals (bg, surface, surface-hi, surface-top) and from containers. Soft GPUI shadows mark only things that float above the page.

### Shadow Vocabulary
- **Small** (`shadow_sm`): the slider thumb.
- **Medium** (`shadow_md`): the extended FAB, the reader play button, generated covers at rest.
- **Large** (`shadow_lg`): the floating player bar, side sheet, speed popover, snackbar, and covers on hover.

### Named Rules
**The Float-Only Shadow Rule.** A shadow means the element floats over content or is being pointed at. In-flow cards and the drawer stay flat.

## Shapes

Pills for anything you press or type into: buttons, nav items, search input, segmented groups, switches, badges, progress tracks. Containers round by size: chips 8px, outlined inputs, covers and snackbar 12px, FAB and drawer card 16px, cards 20px, onboarding panels 24px, hero card, player bar and side sheet 28px. The play button is a rounded square (56px, 18px radius). Covers are 2:3 with clipped corners.

## Components

### Buttons
- **Shape:** full pill, 40px tall, 20px sides (16px left when an 18px icon leads), Figtree 600 14px.
- **Filled:** `primary` / `on-primary`; the screen's main action (Resume, Add a story).
- **Tonal:** `secondary-container` / `on-secondary-container`; secondary actions (Import).
- **Outlined:** 1px `outline` border, `primary` text. **Text:** `primary` text, 12px sides.
- **Hover:** filled and tonal mix 10% / 8% toward their on-color; outlined and text get an 8% `primary` state layer. Icon buttons are 40px circles with an 8% `text` layer and 20px `muted` icons.

### Extended FAB
52px tall, 16px radius, `primary-container`, 22px icon, Figtree 600 15px, medium shadow. One per screen: Add story on the Library (it opens Find, where links are pasted).

### Chips and badges
- **Chip:** 24px, 8px radius, `surface-hi` with `muted` 12px 500 text; tags.
- **Badge:** 24px pill in a tonal container pair, 12px 600; status (WIP in secondary, Complete in tertiary, Top pick, In your library).

### Cards / Containers
- **Card:** `surface`, 20px radius, flat.
- **Hero card:** `primary-container`, 28px radius, 24px padding, cover plus serif title, 6px progress bar on a 14% on-container track, and a filled Resume.
- **Generated cover:** deterministic per title; a pastel field (S 0.62, L 0.80) with a deep band (S 0.38, L 0.30), fandom label top, PT Serif title, author in the band, 4px primary progress strip at the foot. Hover reveals 32px round actions.

### Story card
The one wide card for a story, used by the library's List view and by Find results.
- **Frame:** a `surface` card, 20px radius, 20px padding (16px on Android). Hover draws a 2px `outline` border instead of a fill or shadow, so the chips inside keep their contrast; a selected story's border is 2px `primary`.
- **Content:** an 80px generated cover (64px on Android) at the left, then badges (site in `primary-container`, status, rating as a chip), the PT Serif title at 20px (18px on Android) clamped to two lines, "by author", fandoms, "words · chapters · progress", relationships in `muted` 500 clamped to two lines, a three-line summary and the first 10 tags (8 on Android) plus a "+N more" chip.
- **Actions:** top right. In the library: info, update and delete icon buttons, a select check while selecting, or a spinner with "Updating…". In Find: Add, Downloading… or In library (on Android, a full-width button at the foot). The rest of the card opens the story (library) or its details (Find).
- **Relationships:** sites list relationship tags first, written "A/B" or "A & B", so the leading run of tags shaped like that is shown as relationships and the rest as tags.

### Details page
A full page about one story, for library stories and Find results alike: a card holding the 200px cover (120px on Android), the badges, the PT Serif title at 30px (22px on Android), author, words, chapters, reading progress, fandoms and the actions; then Summary, Relationships and Tags sections, and the source link. A library story offers Resume, Check for new chapters and Delete. A Find result offers Add and Open in browser.

### Find results
Find is also where stories are added by link: a link typed, pasted (the Paste button) or shared into the search box shows the story's preview card in place of the results, with Download to library and Clear.

Only AO3 is searched until the user turns another site on; at least one stays on. Every site's results go into one list, each card wearing its site badge and, after words and chapters, the site's own popularity facts ("3.5k kudos · 78k hits · Updated 2024-02-03", votes and reads on Wattpad). Sites that answer within 3s of a request are interleaved first match by first match; later answers and "Load more" go below what is on screen, so the list never jumps. With more than one site and a sort other than Best match, each arrival is sorted among itself instead, and a `muted` 13px line under Sort by says Wattpad's results are sorted among those loaded. AO3 alone keeps AO3's own order. The site chips above filter the list, and a site that failed gets a card with Try again.

- **Filter sheet (Find):** a `tertiary-container` **Filters** chip (with the count, "Filters · 3") sits before the site chips; each active filter is a removable `secondary-container` chip under them, with Clear all. The chip opens one grouped sheet (desktop: a 460px side sheet; Android: a tall bottom sheet) with a Search button at its foot. Groups, in order: What to find (Fandom, Relationship, Characters, Tags, Title, Author), Narrow down (Rating, Warnings, Category, Status, Crossovers, One chapter only, Length, Language, Updated), Popularity (folded until opened or set), Sort by (and Direction), Hide (Leave out these tags, Hide authors, Hide stories with these words). Choices are wrapping toggle chips or segmented buttons; typed ranges are outlined fields with a red hint when unreadable. With Wattpad on, AO3-only controls are not shown and a line at the top says "Search only AO3 to use all of its filters." with an Only AO3 button. A `muted` 13px line under the results counts the works the filters hid.
- **Filter sheet (Library and groups):** the same sheet and removable chips, applied at once, with "Show 12 stories" at its foot. The Filters chip sits left of the Gallery / List toggle (Android: a 48px `tertiary-container` icon button right of the search box). Groups, in order: Sort by (one choice, remembered, not counted as a filter), Reading, Status, Rating, Fandom, Website. Only values the shelf's stories have are listed, each with its count ("Naruto · 16"); fandoms go most used first, under the short name readers use.

- **AO3 log-in:** logged out, Settings › Sources shows user name, password (masked) and Log in, with the paste-a-cookie row below; logged in, "Logged in as …" and Log out. While logged out with AO3 chosen, Find shows a `muted` 13px "Logged out of AO3: it hides some works from guests." with the same boxes inline (desktop) or a Log in button opening the form in a bottom sheet on the `surface` color (Android), where errors show in a `danger-container` box because a snack bar would hide under the sheet.

### Inputs / Fields
- **Pill (search):** 48px, `surface-hi` fill, 20px leading icon, Figtree 15px.
- **Outlined:** 48px, 12px radius, 1px `outline`.
- **Focus:** border becomes 2px `primary`; the leading icon turns `primary`. Selection is `primary` at 35%.
- **Tag picker (Find):** picked tags sit above an outlined field as 32px chips, 8px radius, `secondary-container` with a 16px close icon (Android: `InputChip`). Two or more typed letters open a `surface` list below the field with a 1px `outline` border: up to 8 AO3 tag names (14px rows, hover 6% text tint), then one `muted` 13px status line ("Asking AO3…" with a spinner, no match, or AO3 busy). Enter picks the matching or first name. When no name matches the text exactly, a last `muted` row offers *Use "…" as typed* (AO3's list can leave out a real tag such as "Naruto"). Only picked tags are searched, since AO3 matches tag names exactly.
- **Popular in a fandom (Find):** once a fandom is picked, the empty Relationship, Characters and Tags boxes show `muted` 13px "Popular in Naruto" and up to 8 of AO3's most-used tags for it as toggle chips labeled "name · 22k" (Android: `ActionChip`s in one row that scrolls sideways, since long ship names would stack eight lines deep); a tap picks one. While AO3 is asked, a 14px spinner and "Asking AO3 what is popular…".

### Navigation
Drawer items are 48px pills with 22px icons and 14px labels, in this order: Library, Find stories, Lists, Activity, Your reading, Settings. Selected: `secondary-container` fill, bold label, Phosphor fill icon. Unselected: `muted`, 6% `text` hover layer. The mark (30px, `primary`) and wordmark (22px bold) head the drawer, a 13px greeting below.

- **Rail:** in narrow windows, 56px icon-only pills with the same selected state and a tooltip naming the destination. Only the mark heads the rail; the greeting and the voices card are hidden, and the Activity count rides as a badge on its icon.

### Scrollbar (desktop)
Every page, sheet and dialog list that scrolls up and down has one, shown only when the content is taller than its view. A thin rounded thumb in `text` at 24%, 6px in from the right edge (clear of the window's resize edge), at least 32px long; under the pointer or while dragged it widens from 5 to 8px, darkens to 46% and shows a faint track. Drag it or click the track. In the reader's scroll layouts it shows only while the bars are up.

### Segmented buttons, slider, switch
- **Segmented:** 40px outlined pill split equally, 1px `outline` dividers; the selected segment fills `secondary-container` and leads with a 16px check. The library's Gallery / List toggle is one, right of the "All stories" heading.
- **Slider:** 6px thick track in `secondary-container`, `primary` fill, 20px `primary` thumb with a small shadow.
- **Switch:** 52 by 32 pill. Off: `surface-top` with 2px `outline` border and a 16px `outline` thumb. On: `primary` track, 24px `on-primary` thumb carrying a 14px `primary` check.

### Player and voice signature
- **Player bar:** floating `surface-hi` pill-ended bar (28px radius), chapter progress at left, transport centered with the 56px `primary-container` play button, voice and speed at right.
- **Spoken sentence:** a translucent tint of `secondary` at 32% alpha, moving sentence by sentence; translucency keeps it legible on every page color.
- **Waveform:** four 3px pill bars, 2px apart, resting at 6/10/7/9px, animating 4 to 18px on 620/480/700/540ms loops while speaking.

### Loading and feedback
- **Skeleton:** `surface-top` blocks breathing between 45% and 100% opacity over 1300ms.
- **Spinner:** Phosphor circle-notch rotating once per 900ms; rides on the play button while the voice prepares. Under reduce-motion it holds still and breathes opacity 0.35 to 1 over 1200ms.
- **Linear indeterminate:** 4px `surface-top` track, a 36%-wide `primary` segment sweeping every 1400ms. Under reduce-motion the bar fills the track and breathes opacity 0.3 to 1 over 1400ms.
- **Snackbar:** inverse colors (`text` background, `bg` text), 12px radius, large shadow, check or warning icon; 4s, 8s for errors.

### Motion
Easing is an emphasized decelerate, `1 - (1 - t)^4`. Arrivals fade in and rise 10px over 320ms; the snackbar rises 16px over 260ms; side sheets fade and slide 48px from the right over 300ms; the speed popover arrives in 220ms. The reduce-motion preference sets rise and slide to zero (fades remain), freezes skeletons, rests the waveform, stills the onboarding narration demo, and turns the spinner and linear loader into opacity breathing.

### Iconography
Phosphor regular at 16 to 22px, colored by role; the fill variant marks selected destinations and active transport. The Fander mark is an authored stroke SVG: an open page whose three lines leave as concentric sound waves.

## Do's and Don'ts

### Do:
- **Do** take every color from a `Theme` role and test new on/container pairs in `roles_keep_contrast` across all ten swatches and both themes.
- **Do** pair each container with its own on-container color.
- **Do** use pills (full radius) for buttons, nav items, inputs, segmented groups and badges, and 16 to 28px radii for containers.
- **Do** set story titles in PT Serif and interface text in Figtree, sentence case.
- **Do** use Phosphor regular icons, switching to the fill variant for selected or active states.
- **Do** run arrivals with the decelerate easing in 220 to 320ms and drop movement (keep fades) under reduce-motion.

### Don't:
- **Don't** hard-code seed hex values into widgets; the user can change both seeds.
- **Don't** use Lucide or Google Material icons; the owner ruled both out.
- **Don't** use pure gray or pure black interface chrome; neutrals carry the primary hue, and pure black is only the Black reading page.
- **Don't** put shadows on in-flow cards or the drawer; shadows mark floating layers.
- **Don't** add uppercase tracked labels; labels are sentence case.

## Website

The public page (`website/`) is this system at poster scale, for persuading rather than operating. It keeps the tonal pairs, Figtree, the serif, pills and the spoken-sentence tint, and adds:

- **Hour fields:** full-bleed flat fields with hard edges, one tonal pair each, in night order: blush 9:40, periwinkle 10:05, deep indigo 11:15, near-black 12:50, mint 7:20. Downloads sit on `primary`. Dark mode swaps in the dark pair of the same hue.
- **Clock numerals:** Figtree 700, tabular, 0.74 line height, 100 to 400px, the only text above 88px. They carry the order of the page and never label a heading. Numerals starting with "1" take a larger negative margin so they line up with the text.
- **Serif headings** at 32 to 60px: on this page every headline is the story's voice.
- **Waveform:** 28 bars scaled from the clip's real loudness, so it rests when the voice does.
- **Arrivals:** the 11:15 page turns from Paper to Night once as you reach it (light theme only). No other scroll effects.
- Stories, authors and covers shown are invented samples and say so.
