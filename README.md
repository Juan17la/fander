# Fander

Local-first fanfic / EPUB reader with offline neural read-aloud. No backend: downloads use your own
IP (and AO3 session, if you set one), and voices run on your machine.

```
crates/core     fander-core: downloads (AO3, FicHub), library (SQLite), book parsing, TTS. No UI.
crates/desktop  GPUI desktop app (Windows, Linux).
crates/ffi      flutter_rust_bridge API over fander-core (src/api/fander.rs); Dart bindings are generated.
apps/mobile     Flutter Android app (plan: MOBILE_PLAN.md).
vendor/xattr    one-line Linux fix for a gpui 0.2.2 transitive dep (see Cargo.toml [patch]).
```

## Build & run

Linux (Fedora) system packages:

```bash
sudo dnf install alsa-lib-devel libxkbcommon-x11-devel
```

Debian/Ubuntu: `libasound2-dev libxkbcommon-x11-dev`. Windows: no extra packages.

```bash
cargo run --release -p fander-desktop
```

First build downloads a prebuilt sherpa-onnx static library (linked into the binary).

### Android

Needs Flutter, the Android SDK + NDK, a JDK 17+ with `javac`, and the Rust Android targets:

```bash
rustup target add aarch64-linux-android x86_64-linux-android
cargo install flutter_rust_bridge_codegen --version 2.13.0 --locked
```

```bash
cd apps/mobile && flutter_rust_bridge_codegen generate   # after changing crates/ffi/src/api
cd apps/mobile && flutter run                            # builds the Rust side through cargokit
```

`apps/mobile/assets/{fonts,icons}` are symlinks to `crates/desktop/assets` (one copy for both apps; on Windows enable git symlinks).
Min Android 8.0 (API 26, for AAudio). sherpa-onnx links as shared libraries on Android; cargokit's copy step
(`rust_builder/cargokit/build_tool/lib/src/build_gradle.dart`) is patched to bundle them into the APK.

### Android release build

Release APKs are signed with your own key, kept out of git (`android/.gitignore` covers both files).
Create it once, choosing your own passwords, and keep a backup: Android only installs updates
signed with the same key.

```bash
keytool -genkeypair -v -keystore ~/fander-release.jks -keyalg RSA -keysize 2048 -validity 10000 -alias fander
```

Then create `apps/mobile/android/key.properties`:

```properties
storeFile=/home/<you>/fander-release.jks
storePassword=<your store password>
keyAlias=fander
keyPassword=<your key password>
```

```bash
cd apps/mobile && flutter build apk --release --target-platform android-arm64   # build/app/outputs/flutter-apk/app-release.apk
```

Without `key.properties` the release APK is signed with the debug key (Gradle prints a warning): fine
for testing on your own phone, not for sharing. App icon and notification icon are vector drawables
drawn from `fander-mark.svg` (`android/app/src/main/res`); `res/raw/keep.xml` keeps drawables that
are only looked up by name, which release resource shrinking would otherwise strip.

## Using it

- **First launch** walks you through your name, accent colors, reading style, your languages and the one-time voice download (~130 MB).
- **Library**: generated covers with fandom, tags, status and % read; "Continue reading" at the top; search by title, author, tag or fandom. Hover a cover to update or delete it.
- **Add story**: paste an AO3 / FanFiction.net (or any FicHub-supported) link, press **Look up**, check the preview (summary, tags, words, chapters, status), then **Download to library**. Re-downloading a story already in the library updates it and keeps your place.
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

## Design

Material-leaning tonal system in pastel, light and dark (`crates/desktop/src/theme.rs`); product context in `PRODUCT.md`, direction in `.impeccable/surfaces/`.
UI font Figtree; reading fonts PT Serif, Crimson Text, Atkinson Hyperlegible (all SIL OFL, `crates/desktop/assets/fonts`).
Icons: Phosphor (MIT, `crates/desktop/assets/icons/LICENSE-phosphor.txt`) plus the authored Fander mark (`fander-mark.svg`).

## Dev

```bash
cargo test -p fander-core -p fander-desktop
cargo test -p fander-core -- --ignored                                     # TTS + translation tests (download the models, ~1.4 GB)
cargo run --release -p fander-core --example smoke -- <story-url-or-file>  # download + parse + TTS timing
FANDER_DEV_PAGE=settings cargo run -p fander-desktop  # debug builds only: open a page directly
                                                       # (library, download, settings, onboarding, reader, typography, voices, contents, translate, opening, lookup)
```

## Branches

- `main`: released code only. It changes only by merging `develop`.
- `develop`: integration branch. Every feature merges here first.
- `feature/<name>`: one branch per feature or piece of the implementation, cut from `develop`.

```bash
git checkout develop && git pull
git checkout -b feature/<name>
# ...commit work...
git checkout develop && git merge --no-ff feature/<name>
# when develop is ready to release:
git checkout main && git merge --no-ff develop
```

Machine-specific build settings go in `.cargo/config.toml`, which is not tracked.
