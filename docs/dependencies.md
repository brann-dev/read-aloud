# What it is built from

The rule: open source only, MIT or Apache-2.0 where there is a choice, nothing under GPL,
AGPL, LGPL or a non-commercial licence in what we ship as our own code.
`node scripts/check-licences.mjs` holds every Rust and npm package to the list of allowed
licences (609 packages on 2026-12-29), and CI runs it.

## The model and other data

| What | For | Licence | Note |
| --- | --- | --- | --- |
| Kokoro-82M v1.0, ONNX with durations (`onnx-community/Kokoro-82M-v1.0-ONNX-timestamped`, pinned commit) | The voice. Downloaded on first run, 99 MB with 12 voices. | Apache-2.0 | Its author says the training data includes synthetic speech from commercial services ([open-items.md](open-items.md), item 9). |
| `PeterReid/graphemes_to_phonemes_en_us` and `_gb` | Weights of the network that guesses unknown words, 3 MB each, inside `crates/g2p-fallback`. | Apache-2.0 | Stated on the model cards only: neither repository has a licence file. |
| misaki's pronunciation dictionaries, inside `misaki-rs` | Words to sounds. | MIT | The "silver" dictionary was made by running espeak-ng (GPL-3.0) over a word list. Both are used (the owner, 2026-12-29: not a concern); the "gold" one alone would mean more guessed words. |
| ONNX Runtime 1.32.0, Microsoft's build, inside the installer | Runs the model. | MIT | Windows x64 and arm64, macOS arm64, Linux x64 and arm64. No Intel Mac. |

## Rust, used directly

| Package | For | Licence | Runs on | Decided against |
| --- | --- | --- | --- | --- |
| `ort` =2.0.0-rc.15 | Calls ONNX Runtime. A release candidate: there is no stable 2.0. | MIT OR Apache-2.0 | all three | sherpa-onnx: leaves out unknown words silently, no durations, slower Kokoro ([results](results/speech-engines.md)). |
| `misaki-rs` =0.12.0, without its `espeak` feature | Text to Kokoro's phonemes: dictionaries, numbers, abbreviations, which reading of a word. | MIT | all three | espeak-ng (GPL-3.0), which Kokoro's own tools use. |
| `sentencex` | Where sentences end ("Dr." is not an end). | MIT | all three | Cutting at full stops by hand. |
| `ureq` 3 with rustls | The download of the voices. Blocking: one thread, no async runtime. | MIT OR Apache-2.0 | all three | reqwest, which brings tokio for one download. |
| `sha2` | Checks every downloaded file. | MIT OR Apache-2.0 | all three | Taking the digest from the TLS library, which would tie the two together. |
| `rodio` 0.23, playback only | Sound out of the speakers (WASAPI, CoreAudio, ALSA through `cpal`). | MIT OR Apache-2.0 | all three | The web view's audio element: on Linux it needs GStreamer plugins. |
| `rusqlite` 0.44 with `bundled` (SQLite 3 compiled in; the C source is public domain) | The library: texts, chapters, the place in each. | MIT | all three | sqlx, which brings an async runtime. A JSON file, which is written whole at every saved place. A key-value store in pure Rust (redb), which has no SQL to search and sort with. |
| `tauri` 2 | The window, on the system's web view. | Apache-2.0 OR MIT | all three | The brief's choice. |
| `serde`, `serde_json`, `thiserror` | JSON, error types. | MIT OR Apache-2.0 | all three | |

## The screens (npm)

| Package | For | Licence | Decided against |
| --- | --- | --- | --- |
| `react`, `react-dom` 19 | The screens. | MIT | The brief's choice. |
| `@tanstack/react-router` | The three pages and the way between them. | MIT | The brief's choice. |
| `@tanstack/react-query` | What the backend says, kept in one place and updated from its events. | MIT | The brief's choice. |
| `@tauri-apps/api` | Calls the Rust side and hears its events. | Apache-2.0 OR MIT | |
| `vite`, `@vitejs/plugin-react`, `typescript` (build only) | The build and the typecheck. | MIT, MIT, Apache-2.0 | The brief's choice. |
| `vitest`, `happy-dom`, `@testing-library/react`, `@testing-library/dom` (tests only) | The tests. | MIT | jsdom: slower, and more than these tests need. |
| `@tauri-apps/cli` (build only) | Builds the installers. | Apache-2.0 OR MIT | |

Packages are pinned to exact versions and installed from the lockfile with no install
scripts run (`.npmrc`).

## Licences in the tree that are not MIT, Apache-2.0, BSD or ISC

| Licence | Where | What it asks |
| --- | --- | --- |
| MPL-2.0 | `selectors`, `cssparser`, `cssparser-macros`, `dtoa-short` (Tauri's HTML handling), `option-ext` (Tauri's folders), and `lightningcss` (Vite's CSS tool, build only) | Changes to those files stay MPL. We change none, so naming where their source is suffices. It does not reach our code. |
| Unicode-3.0 | ICU data packages (`icu_*`, `zerovec`, ...) through Tauri's URL handling | Keep the notice. |
| CDLA-Permissive-2.0 | `webpki-roots`: the list of certificate authorities for HTTPS | Keep the notice. |
| Zlib | `foldhash`, `zlib-rs` | Keep the notice. |
| Unlicense | `isbot`, through TanStack Router | Nothing. |

## What the system brings, and an installer may carry

| | Licence | Note |
| --- | --- | --- |
| WebView2 (Windows) | Microsoft's own | Part of Windows 11, and of most Windows 10. The installer fetches it when it is missing. |
| WebKitGTK, GTK (Linux) | LGPL-2.1 or later | The `.deb` uses the system's. The AppImage carries copies: passing those on is allowed, with their notices, and does not reach our code since they stay separate libraries. |
| ALSA's library (Linux) | LGPL-2.1 or later | The system's, never shipped. |
| Visual C++ runtime (Windows): `msvcp140.dll`, `msvcp140_1.dll`, `vcruntime140.dll`, `vcruntime140_1.dll` | Microsoft's own, not open source; free to pass on with a program built with Visual Studio | **Carried by the Windows installer**, beside the program (the owner's choice, 2026-12-29): `onnxruntime.dll` asks for them and a Windows that never had the runtime installed lacks them. Copied from the build machine's Visual Studio by `scripts/fetch-onnxruntime.mjs`, never kept in the repository. Decided against: building ONNX Runtime ourselves with the runtime inside (an hour of CI for each version), and having the installer run Microsoft's (asks for an administrator). |
