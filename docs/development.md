# Building and developing Fander

## Layout

```
crates/core     fander-core: search and downloads (AO3, SquidgeWorld, Wattpad, FicHub), library (SQLite), book parsing, TTS. No UI.
crates/desktop  GPUI desktop app (Linux, Windows, macOS).
crates/ffi      flutter_rust_bridge API over fander-core (src/api/fander.rs); Dart bindings are generated.
apps/mobile     Flutter Android app (plan: MOBILE_PLAN.md).
vendor/xattr    one-line Linux fix for a gpui 0.2.2 transitive dep (see Cargo.toml [patch]).
vendor/gpui     gpui 0.2.2 with two X11 fixes for computers without a GPU, marked "Fander patch" (same place).
```

## Build & run

Linux (Fedora) system packages:

```bash
sudo dnf install alsa-lib-devel libxkbcommon-x11-devel
```

Debian/Ubuntu: `libasound2-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev`. Windows: Visual Studio Build Tools (C++). macOS: Xcode (its Metal compiler builds the shaders).

CI (`.github/workflows/`): `desktop.yml` runs the Rust tests on Linux for every pull request;
`android.yml` runs `flutter analyze` and `flutter test` when the mobile app or the Rust it uses changes, and builds the arm64 APK on manual runs.
`release.yml` builds every platform on a `v*` tag and publishes a GitHub release with
`fander-<tag>-windows-x64.exe`, `-x86_64.AppImage`, `-macos-universal.dmg` and `-android-arm64.apk`
(the website's download buttons pick these names). Release APKs are signed in CI from the repository secrets
`ANDROID_KEYSTORE_BASE64` (`base64 -w0 fander-release.jks`), `ANDROID_STORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD`.

```bash
git tag v0.1.0 && git push origin v0.1.0   # build everything and publish the release
```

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

## Design

Six looks, light and dark, with a Material-leaning pastel tonal system as the default (`Look` in `crates/desktop/src/theme.rs` and `apps/mobile/lib/theme.dart`, kept in step); product context in [`PRODUCT.md`](../PRODUCT.md), design tokens in [`DESIGN.md`](../DESIGN.md).
UI font Figtree (Inter in Cupertino, Space Grotesk in Brutalist); reading fonts PT Serif, Crimson Text, Atkinson Hyperlegible (all SIL OFL, `crates/desktop/assets/fonts`).
Icons: Phosphor (MIT, `crates/desktop/assets/icons/LICENSE-phosphor.txt`) plus the authored Fander mark (`fander-mark.svg`).

## Dev

```bash
cargo test -p fander-core -p fander-desktop
cargo test -p fander-core -- --ignored                                     # TTS + translation tests (download the models, ~1.4 GB)
cargo test -p fander-core live_search -- --ignored --nocapture              # search and download on every site, live, with timings
cargo run --release -p fander-core --example smoke -- <story-url-or-file>  # download + parse + TTS timing
FANDER_DEV_PAGE=settings cargo run -p fander-desktop  # debug builds only: open a page directly
                                                       # (library, download, find, settings, onboarding, reader, typography, voices, contents, translate, opening, lookup)
```

More debug-build hooks, for screens that need AO3 or a log-in. Use a throwaway `FANDER_DATA_DIR` with them.

- `FANDER_DEV_SAMPLE=1` (desktop): invented stories and groups in an empty library, a pretend AO3 log-in, and no requests
  for the Lists screens. `FANDER_DEV_SAMPLE=expired` makes the personal lists fail as an expired log-in does.
- `FANDER_DEV_PAGE=lists` (desktop): the Lists page. Also `lists-later`, `lists-history`, `lists-bookmarks`, `lists-subs`,
  `lists-subs-stories`, `lists-subs-authors`, `lists-collections`, `lists-group`, `lists-author`, `lists-profile`,
  `lists-details` and `lists-details-marked`. The logged-in ones need `FANDER_DEV_SAMPLE`. Checks that run themselves:
  `lists-details-forget` and `lists-later-forget` forget the account as log-out does (the buttons and the list must go back
  to unmarked and the Lists page), and `lists-switch` / `lists-switch-author` go to Find while AO3 answers and come back
  (the list or author page must not stay a skeleton).
- `FANDER_DEV_PAGE=find-filters` (desktop): the filter sheet open. `FANDER_DEV_FILTERS` takes a comma-separated list of
  `wattpad` (both sites on), `chips` (several filters set, sheet closed), `error` (a range AO3 can't read), `fake`
  (made-up results) and `live` (a real AO3 search). `FANDER_DEV_SHEET_SCROLL=600` scrolls the sheet down that far.
- `flutter run --dart-define=FANDER_SAMPLE_AO3=true` (Android, debug only): a pretend AO3 log-in with invented lists;
  links and names without `sample_` in them still ask AO3.

## Branches

- `main`: released code only. It changes only through a pull request from `develop` with the `test` check passing; GitHub refuses direct pushes.
- `develop`: integration branch. Every feature merges here first.
- `feature/<name>`: one branch per feature or piece of the implementation, cut from `develop`.

```bash
git checkout develop && git pull
git checkout -b feature/<name>
# ...commit work, push, and open a pull request into develop (see CONTRIBUTING.md)...
# when develop is ready to release (maintainer):
gh pr create --base main --head develop --title "Release X.Y.Z"
gh pr merge develop --merge   # once the test check passes; then tag main
```

Machine-specific build settings go in `.cargo/config.toml`, which is not tracked.

## Website

The landing page lives in [`website/`](../website): `index.html`, `style.css` and a small script, with no
build step and no outside requests. `website/release.mjs` writes the latest GitHub release into `index.html`
(download links, sizes, version, date and the first sentence of each "New" item in the changelog).
`.github/workflows/pages.yml` runs it on every push to `main` that touches the site and after every release,
so nothing needs editing by hand; it fails rather than publish a button without a file.
Serve the folder with `python3 -m http.server -d website`. `node website/js/pick.test.mjs` checks which file
each platform gets and what the script writes. The voice clips in `assets/voices` and the Spanish text in
`js/main.js` were made with Fander; their sentence times are in `js/main.js`. The stories shown are invented samples.
If the site moves off `https://juan17la.github.io/fander/`, update the URL in `index.html`, `robots.txt` and `sitemap.xml`.
