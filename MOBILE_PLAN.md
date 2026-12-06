# Mobile (Android) plan

Flutter UI over the unchanged `fander-core`, through flutter_rust_bridge. Same pages as desktop:
onboarding, library, download, reader, settings. Android only; iOS and sync are out of scope.

## Phase 1: Prove the core runs on Android

- `crates/ffi`: thin flutter_rust_bridge crate re-exporting core.
  Library (`list`, `add`, `remove`, `set_progress`, settings), sources (`fetch_info`, `download`,
  `Incoming::from_file`), TTS (`install_model` with progress, `Speaker` as an opaque handle polled for
  `state()`), books (`book::open` as an opaque `Document` with `chapter(i)`, so huge books never cross
  the bridge whole).
- `apps/mobile`: Flutter app, Android only, Rust built by frb's cargokit for `arm64-v8a` (+ `x86_64`
  for the emulator).
- Data dir: `dirs::data_dir()` is `None` on Android; add a `set_data_dir()` override in
  `crates/core/src/paths.rs`, called at startup with Flutter's `path_provider` directory.
- Riskiest first: sherpa-onnx (desktop uses a prebuilt desktop static lib; Android needs the
  official Android `.so`) and rodio/cpal AAudio playback on a real device.
- Done when: a throwaway screen on a phone pastes an AO3 link, downloads it, lists it, opens it as
  plain text and speaks one sentence.

## Phase 2: Desktop parity

- Design system: port `theme.rs` / `DESIGN.md` tokens to `ThemeData` (light/dark, custom
  primary/secondary), fonts from `crates/desktop/assets/fonts`, `phosphor_flutter` icons.
- Onboarding: name, colors, reading style, voice download with progress.
- Library: covers, Continue reading, search, update/delete (long-press instead of hover).
- Add story: paste, look up, preview, download; re-download keeps the position.
- Reader (Scroll): lazy `ListView.builder` per chapter, typography sheet, contents sheet, progress via
  `set_progress`.
- Read-aloud bar: play/pause, prev/next sentence, speed, voice picker with previews, highlight from
  `SpeakState`, tap a sentence to read from there.
- Settings: everything desktop has, including the AO3 cookie.
- Done when: each screen in `.impeccable/review/*.png` has a working mobile equivalent.

## Phase 3: Mobile-native and ship

- Background listening: foreground service + lock-screen/headset controls via `audio_service`,
  forwarding to the Rust `Speaker`.
- Share intent: share an AO3/FFN link from the browser straight into Add story.
- File import (EPUB/HTML/TXT) via the system picker.
- Pages layout with swipe / edge taps.
- Signed release APK, CI build, low-end device check (first-sentence latency, memory on a huge book,
  battery over an hour of listening).

Branches: one `feature/mobile-*` per bullet group, cut from `develop`.
