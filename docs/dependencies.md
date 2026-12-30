# What it is built from

The rule: open source only, MIT or Apache-2.0 where there is a choice, nothing under GPL,
AGPL, LGPL or a non-commercial licence in what we ship as our own code. There is one exception,
[LAME, which is under the LGPL](#lame-and-the-lgpl) ([open-items.md](open-items.md), item 20).
`node scripts/check-licences.mjs` holds every Rust and npm package to the list of allowed
licences (742 packages on 2026-12-30) and lets LAME's two through by name; CI runs it.
`node scripts/notices.mjs` collects the texts of those that end up in the app (503, tests and build
tools left out) for the [Licences page](architecture.md#the-licences).

## The model and other data

| What | For | Licence | Note |
| --- | --- | --- | --- |
| Kokoro-82M v1.0, ONNX with durations (`onnx-community/Kokoro-82M-v1.0-ONNX-timestamped`, pinned commit) | The voice. Downloaded on first run, 99 MB with 12 voices (`model_quantized.onnx`); on request also in full detail, 326 MB (`model.onnx`, the same model with 32-bit weights). | Apache-2.0, both files | Its author says the training data includes synthetic speech from commercial services ([open-items.md](open-items.md), item 9). |
| Phonon 31M English (`gradium/phonon-31m-en`, pinned commit), `model.q8.gguf`, and twelve of the voices in `gradium/phonon-voices` (pinned commit) | The set Storyteller. Downloaded when somebody asks for it, 68 MB. | Apache-2.0, both | The first has the text of the licence, the second says it on its page. Out of 32 voices for English the twelve are the makers' own first ones, less those that a recogniser of speech understood less well, or that said a word twice. |
| The network that finds the words in the sound, inside `crates/word-times`, 149 KB | When each word is said, for an engine that does not tell. | ours, Apache-2.0 | Taught here with speech by Kokoro, reading texts that are free to use (`crates/word-times/data/NOTICE.md`). |
| `PeterReid/graphemes_to_phonemes_en_us` and `_gb` | Weights of the network that guesses unknown words, 3 MB each, inside `crates/g2p-fallback`. | Apache-2.0 | Stated on the model cards only: neither repository has a licence file. |
| misaki's pronunciation dictionaries, inside `misaki-rs` | Words to sounds. | Apache-2.0 (`misaki-rs` itself is MIT) | The "silver" dictionary was made by running espeak-ng (GPL-3.0) over a word list. Both are used (the owner, 2026-12-29: not a concern); the "gold" one alone would mean more guessed words. |
| spaCy's rules for words and the word tagger of its `en_core_web_sm`, inside `misaki-rs` | Whether "record" is a noun or a verb. | MIT | |
| ONNX Runtime 1.32.0, Microsoft's build, inside the installer | Runs the model. | MIT | Windows x64 and arm64, macOS arm64, Linux x64 and arm64. No Intel Mac. |

## Rust, used directly

| Package | For | Licence | Runs on | Decided against |
| --- | --- | --- | --- | --- |
| `ort` =2.0.0-rc.15 | Calls ONNX Runtime. A release candidate: there is no stable 2.0. | MIT OR Apache-2.0 | all three | sherpa-onnx: leaves out unknown words silently, no durations, slower Kokoro ([results](results/speech-engines.md)). |
| `ptts` =0.10.2, `xn` =0.2.16 and `xn-gemm` =0.20.2, without their extras | Run Phonon: `ptts` is its makers' own runtime in Rust, the other two the arithmetic under it (`xn-gemm` is named only to switch off a cache). With what they need, 45 packages, none of which was here before, and none of the others moved. No library to ship, nothing linked, no C compiled; no build script fetches anything (each was read). | MIT OR Apache-2.0 | Linux x64: run here. Windows x64, macOS arm64: [nobody has yet](#phonon-on-other-systems). | An ONNX export of Phonon for the runtime that is here already: there is none by its makers. Their C++ one for the browser: a second language in the build. `ptts`' own setting for the pace, `duration_delta`: 1.2 times at best. Its 8-bit arithmetic: fast only when compiled for processors with AVX, which not all have ([architecture](architecture.md#the-second-engine)). |
| `misaki-rs` =0.12.0, without its `espeak` feature | Text to Kokoro's phonemes: dictionaries, numbers, abbreviations, which reading of a word. | MIT | all three | espeak-ng (GPL-3.0), which Kokoro's own tools use. |
| `sentencex` | Where sentences end ("Dr." is not an end). | MIT | all three | Cutting at full stops by hand. |
| `ureq` 3 with rustls | The download of the voices, and the page behind a link. Blocking: one thread, no async runtime. | MIT OR Apache-2.0 | all three | reqwest, which brings tokio for one download. |
| `fs4` 1, without its locks for async runtimes | How much room there is on the disk, to say so before two gigabytes are fetched. One new package on the systems' own calls (`rustix`, `windows-sys`), which are here through others. | MIT OR Apache-2.0 | all three | Calling the systems ourselves: `unsafe`, and two of the three untried. `sysinfo`: a dozen packages for one number. Finding out when the disk is full: then nothing else on the computer can write either. |
| `sha2` | Checks every downloaded file. | MIT OR Apache-2.0 | all three | Taking the digest from the TLS library, which would tie the two together. |
| `rodio` 0.23, playback only | Sound out of the speakers (WASAPI, CoreAudio, ALSA through `cpal`). | MIT OR Apache-2.0 | all three | The web view's audio element: on Linux it needs GStreamer plugins. |
| `rusqlite` 0.44 with `bundled` (SQLite 3 compiled in; the C source is public domain) | The library: texts, chapters, the place in each. | MIT | all three | sqlx, which brings an async runtime. A JSON file, which is written whole at every saved place. A key-value store in pure Rust (redb), which has no SQL to search and sort with. |
| `dom_smoothie` 0.20 on `dom_query` 0.30 | Finds the article on a web page: a port of the Readability behind Firefox's reader view. The parser under it (`html5ever`) reads e-books too, and is the one Tauri brings. | MIT | all three | Scoring written here: Readability's rules took years of odd pages. `legible` gave the same words on the trial pages, with a second HTML parser and `regex`. `article_scraper` is GPL-3.0. |
| `quick-xml` 0.43 | The XML in e-books and Word files, as a row of tags: expands no entity a file declares. Tauri brings it. | MIT | all three | `roxmltree`: builds a tree and does expand them. |
| `zip` 9, deflate only | The archive that an e-book or a Word file is. Read in memory, with bounds of ours. | MIT | all three | `epub` is GPL-3.0; `rbook`, `docx-rust` and `docx-lite` do not say what is front matter, a note or a tracked deletion, which is most of the work. |
| `pulldown-cmark` 0.13 | Markdown. | MIT | all three | `comrak`: three times the size, for writing HTML. |
| `hayro-interpret` 0.10, with its fonts and without its character maps | The letters on a PDF's page and where each stands; lines, columns and paragraphs are put together here. The crate forbids `unsafe` in itself. Its stand-ins for the 14 standard fonts are PDFium's (BSD-3-Clause, 240 KB). | MIT OR Apache-2.0 | all three | `pdf-extract`, `pdf_oxide`, `unpdf`, `pdf-inspector`, `oxidize-pdf`: all give text, but with the labels of drawings, notes and page heads in it, and without the places needed to take them out. PDFium: a library file of its own for each system. MuPDF is AGPL-3.0. |
| `flate2`, `zlib-rs` | Measures what a PDF's parts unpack to before they are. Already here through Tauri. | MIT OR Apache-2.0; Zlib | all three | |
| `encoding_rs` | Files and pages that are not UTF-8. | (Apache-2.0 OR MIT) AND BSD-3-Clause | all three | Guessing the encoding as well (`chardetng`): what is not marked is taken for Windows-1252, and the voices read English. |
| `unicode-normalization`, `url`, `percent-encoding` | Accents in one piece, and off a word that is only known without; addresses; a file's name on its way from the page. Already here through others. | MIT OR Apache-2.0 (the first also Unicode-3.0) | all three | |
| `mp3lame-encoder` 0.3 on `mp3lame-sys` 0.2, which has LAME 4.1's C source in it, the same as LAME's own release | Writes MP3 files, for "Save as MP3". Compiled in, with a C compiler and nothing else, and without LAME's code for particular processors. | LGPL-3.0; LAME itself LGPL-2.0 or later | all three | The MP3 encoders under a permissive licence (`rusty_mp3`, `oxideav-mp3`): months old, and where their code comes from is unchecked. Shine: LGPL as well. M4B: every AAC encoder is encumbered (`fdk-aac`), abandoned (`vo-aacenc`) or months old, and Linux has none of its own. |
| `symphonia` 0.6 (tests only) | Reads the MP3 files back. | MPL-2.0 | all three | Trusting the encoder. |
| `tauri` 2 | The window, on the system's web view. | Apache-2.0 OR MIT | all three | The brief's choice. |
| `tauri-plugin-dialog` 2.9.0, called from Rust only | The system's own window for choosing a folder. Tauri's own, on `rfd` 0.18 (MIT). With what it needs, 7 packages. | Apache-2.0 OR MIT | all three | `rfd` alone: 2 packages, and then opening it on the thread and over the window that each system wants is ours to get right, on two that cannot be tried here. The page's own `<input>`: a web view chooses files with it, and gives a page no folder to write into. A field for a path: nobody knows one. |
| `gio` 0.22 (Linux only) | Asks the desktop to show a file in its folder. GTK brings it: no new package. | MIT | Linux; Windows and macOS are asked with `explorer /select,` and `open -R` | `tauri-plugin-opener` 2.7: 37 packages for one button, among them a second way to speak D-Bus (`zbus`) with its own async runtime. `open` and `opener` without D-Bus open the folder and mark nothing in it. |
| `hyper` 1.13 (HTTP/1, answering only), `hyper-util` 0.1 (its join to tokio), `http-body-util` 0.1, `bytes` 1 | The web server for phones: reads requests, writes answers. What is behind each address is a `match` of ours. | MIT | all three | `axum`: the same hyper with a router and extractors over it, for five addresses. `tiny_http`: small, and without the bounds on time and size that a network one does not trust asks for. |
| `tokio` 1 (network, time) | The web server's connections, on two threads that are there only while it is on. Tauri brings it. | MIT | all three | A thread for each connection: every phone holds one open to be told of changes, and others while a sound is made. |
| `qrcode` 0.15, without its picture formats | Which squares of the code for a phone are dark; the SVG path is drawn here. No packages of its own. | MIT OR Apache-2.0 | all three | `qrcodegen`: as good, and without a change since 2022. `fast_qr`: used by few. |
| `tauri-plugin-updater` =2.14.1, without its `zip` feature (archives as Tauri 1 made them) | Fetches a newer version of the app, checks its signature (minisign, by `minisign-verify`, MIT) and puts it in place. | Apache-2.0 OR MIT | all three | Doing that ourselves, three times. Sparkle and WinSparkle: one system each. Asking GitHub's API for the newest release and only naming it: no jargon-free way to install it for the person. |
| `open` 5 | Shows the page with the installers in the browser, where the app cannot replace itself. | MIT | all three | `tauri-plugin-opener`: the same crate with a D-Bus library, and commands for the page that it need not have. |
| `getrandom` 0.4, `sha2`, `subtle` 2.6 | The secrets that let a phone in: from the system's randomness, kept as digests, compared in constant time. Already here through others. | MIT OR Apache-2.0; `subtle` BSD-3-Clause | all three | `rand`, for a few random bytes. |
| `libloading` =0.9.1 (`crates/helper` with its feature `engine`) | Loads audio.cpp's library while the helper runs. Already here through `ort`. | ISC | all three | Linking with it: then neither the helper nor its tests could be built where the library is not, and Windows would look for it only beside the program. |
| `serde`, `serde_json`, `thiserror` | JSON, error types. | MIT OR Apache-2.0 | all three | |

Exactly 2.14.1 of the updater, because three things were read in its source and are relied on: that
`requireSignedVersion` refuses a file signed for another version, which headers it sends, and what
it does on a system where it was not installed. It brings `reqwest` with `rustls` on `ring`, and
the system's list of certificate authorities (`rustls-platform-verifier`).

Not taken, for the second engine: `tokenizers`, which `ptts` can use to cut a text into its pieces: 23
packages more, for a table and a search that are 160 lines of ours with their tests
(`speech/phonon/tokens.rs`; the two agreed on 2,716 lines of text). Sonic, SoundTouch, Rubber Band and their
wrappers, to speak faster: C or C++, and the last two under the LGPL and the GPL; `speech/stretch.rs` is
230 lines with its tests. `wav2vec2` and other recognisers, to find the words: 95 MB more to download for the same exactness
([results](results/word-times.md)).

Not taken: `cargo-about` (MIT OR Apache-2.0), to collect the licences. It knows Rust packages only, so
the screens' packages, the voices, ONNX Runtime and LAME's notice would need a script beside it; where a
package leaves its licence out it prints the standard text with nobody's name in it, where ours stops and
wants the right one; and CI would compile or fetch one more tool.

Not taken: `if-addrs` or `local-ip-address`, to find this computer's own address. The system
says which address it would send from (`src-tauri/src/phones/home.rs`), and picks the right one
where a list would have those of containers and virtual machines in it.

### Phonon on other systems

`ptts` and `xn` are published by their makers for Python as well, built for Windows x64, macOS on Apple's
processors and Linux, and CI here compiles them for all three. That is a good sign and no trial. Open until
somebody has run Storyteller there ([open-items.md](open-items.md), items 71 and 72): whether it sounds the same,
and whether it is fast. The arithmetic looks at the processor while it runs (AVX2 and AVX-512, or NEON);
one without AVX2 gets plain code, whose speed was not measured.

## audio.cpp, for the voices that ask for a graphics card

Built by `scripts/build-voices.mjs` from its source at commit `0e4a6bba9474` (v0.9.10-preview; the archive's
SHA-256 is in the script), with Ming and Qwen3-TTS only. It comes with the installers as files of its own, beside the
program that loads it.

| What | For | Licence | Runs on | Decided against |
| --- | --- | --- | --- | --- |
| audio.cpp (`0xShug0/audio.cpp`) | Speaks with both engines, from one file each, in C++ and without Python. | Apache-2.0 | all three | PyTorch, which both engines' makers use: 2 to 5 GB, and one build for each make of card. ONNX Runtime: nobody has published a whole Ming for it. Its own server: a port on the computer, and no way to stop within a sentence. Its published builds: with all its engines, and for NVIDIA's cards only or without a card. |
| in it: ggml | The sums, on Vulkan, Metal and the processor. | MIT | all three | CUDA: NVIDIA's cards only, and hundreds of MB more. |
| in it: SentencePiece, with parts of Abseil, Protocol Buffers, Darts-clone and esaxx | Words into the engine's units. | Apache-2.0, BSD-3-Clause, MIT | all three | |
| in it: cJSON, libyaml, utf8proc, llama.cpp's tokenizer, PocketFFT's transform, and single files after others | | MIT, BSD-3-Clause, Unicode | all three | |
| Vulkan SDK 1.4.370.0 (build only) | Headers, and the compiler for the programs that run on a card. What the headers leave in the library is Apache-2.0 or MIT. | Apache-2.0, MIT and others | Windows, Linux | The systems' own packages: Ubuntu 22.04's are too old. |

All the names and texts are in `scripts/notices/audiocpp.txt`, for the licences page. What was
compiled in was read file by file from the build of that commit: **on another commit it has to be looked
at anew**. `lz4` and `cpp-httplib` lie in audio.cpp's source and are not in the library.

| Voice file, fetched on request | Size | Licence |
| --- | --- | --- |
| Audiobook: Ming 3.0 TTS 0.5B, 8 bit (`audio-cpp/Ming-3.0-TTS-0.5B-GGUF`, pinned) | 1,742,280,896 bytes | MIT (inclusionAI) |
| Characters: Qwen3-TTS 1.7B Base, 8 bit (`audio-cpp/audio.cpp-gguf`, pinned) | 2,695,186,240 bytes | Apache-2.0 (Alibaba Cloud's Qwen team) |
| Not offered: Qwen3-TTS 0.6B Base, 8 bit (the same; [open-items.md](open-items.md), item 101) | 1,991,217,728 bytes | Apache-2.0 (the same) |

Their addresses and SHA-256 are in `crates/voices/src/files.rs`. audio.cpp's makers put them in this form. The
repository with Qwen's has the label "other" as a whole, and says Apache-2.0 for these two in its table.

**Audiobook's voices** are the four for English that Ming's makers put into its file: UK_George, US_Emma, UK_Charlotte
and US_James.

**The voices of Characters are nobody's.** Qwen3-TTS speaks like a recording of some seconds. Each of ours was made by
the same team's Qwen3-TTS VoiceDesign 1.7B (Apache-2.0), from a description in words and with no recording of
anybody. They are in the program, 4.2 MB, and each has its description in
[crates/voices/data/voices/README.md](../crates/voices/data/voices/README.md).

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
| MPL-2.0 | `selectors`, `cssparser`, `cssparser-macros`, `dtoa-short` (Tauri's HTML handling), `option-ext` (Tauri's folders), and, never shipped, `lightningcss` (Vite's CSS tool) and `symphonia` (tests) | Changes to those files stay MPL. We change none, so naming where their source is suffices. It does not reach our code. |
| Unicode-3.0 | ICU data packages (`icu_*`, `zerovec`, ...) through Tauri's URL handling | Keep the notice. |
| CDLA-Permissive-2.0 | `webpki-roots`: the list of certificate authorities for HTTPS | Keep the notice. |
| Zlib | `foldhash`, `zlib-rs` | Keep the notice. |
| Unlicense | `isbot`, through TanStack Router | Nothing. |
| LGPL-3.0 | `mp3lame-encoder`, `mp3lame-sys` | See below. |

### LAME and the LGPL

LAME is compiled into the program, which the LGPL allows on conditions. Our own code stays
Apache-2.0; the program as a whole is no longer under permissive licences alone. LAME is under
"version 2 or later", its two wrapper crates under version 3, so version 3 is what counts. Its
section 4, "Combined Works", is the one that applies, and this is how each point is met:

| LGPL-3.0, section 4 | How |
| --- | --- |
| The terms of the whole must allow changing LAME, and taking the program apart to find mistakes in such a change | Apache-2.0 forbids neither, and the notice says so. |
| a) a prominent notice with each copy that LAME is used, and that it and its use are covered by the LGPL | In Settings under About, at the top of the Licences page, in the same file in every installer, and on the page of each release. |
| b) a copy of the GPL and of the LGPL | Both, version 3, in that file. |
| c) where the app shows copyright notices, LAME's among them, and the way to those two texts | On the Licences page, right after its first lines. |
| d) 0) LAME's source as it is in the program, and the rest in a form that can be put together again with a changed LAME, as section 6 of the GPL has it | Our whole source with `Cargo.lock`, at the tag of the release, and LAME's in two archives beside the installers (`scripts/lame-source.mjs`). Section 6 d) of the GPL lets the source be fetched from a server, when it says beside the program where: the text of the release does. |
| e) what is needed to install a changed version | Asked for only where the program is sold in a device. Nothing keeps a changed Read Aloud from running: the app's signature is only asked of a newer version that the app itself fetches. |

Point d) has a second way, a shared library that can be exchanged. It was not taken: the Rust packages
compile LAME in, and three systems would each need the library built and loaded.

**To build the app with a changed LAME**, unpack `mp3lame-sys` (LAME is in its folder `lame/`), change
it, and name it in a file `lame.toml`:

```toml
[patch.crates-io]
mp3lame-sys = { path = "/where/it/is/mp3lame-sys-0.2.1" }
```

Then build as the README says, with that file named: `npm run tauri build -- -- --config /where/it/is/lame.toml`.
Tried on 2026-12-29 with `readaloud-export` and a LAME that called itself 4.7: the MP3 files said so.

**What is not certain.** This is a careful reading and no lawyer's. (1) d) rests on the repository being
public, as it is since 2026-12-30: an installer with LAME in it is not to be given out from a private copy. (2) One file, `fft.c`, has its author's remark that it "may fall under" the GPL (item 20). (3) The
system's web view in the AppImage is under the LGPL too. Its files are separate and exchangeable, which is the
easy case; we say where Ubuntu has the source and keep no copy of our own.

To leave LAME out, use `readaloud-export` with `default-features = false`, take it out of `OURS` and
the notice out of `scripts/notices.mjs`, and the sentence out of About.

## What the system brings, and an installer may carry

| | Licence | Note |
| --- | --- | --- |
| WebView2 (Windows) | Microsoft's own | Part of Windows 11, and of most Windows 10. The installer fetches it when it is missing. |
| WebKitGTK, GTK (Linux) | LGPL-2.1 or later | The `.deb` uses the system's. The AppImage carries copies: passing those on is allowed, with their notices, and does not reach our code since they stay separate libraries. |
| ALSA's library (Linux) | LGPL-2.1 or later | The system's, never shipped. |
| Visual C++ runtime (Windows): `msvcp140.dll`, `msvcp140_1.dll`, `vcruntime140.dll`, `vcruntime140_1.dll` | Microsoft's own, not open source; free to pass on with a program built with Visual Studio | **Carried by the Windows installer**, beside the program (the owner's choice, 2026-12-29): `onnxruntime.dll` asks for them and a Windows that never had the runtime installed lacks them. Copied from the build machine's Visual Studio by `scripts/fetch-onnxruntime.mjs`, never kept in the repository. Decided against: building ONNX Runtime ourselves with the runtime inside (an hour of CI for each version), and having the installer run Microsoft's (asks for an administrator). Microsoft wants the people who get them to be bound to terms that protect them as well as its own do: the Licences page has them. Nobody is made to agree to them by a click, which Microsoft's terms do not ask for in words. |
| The runtime at the beginning of an AppImage | MIT, with libfuse (LGPL-2.1) and others in it | AppImage's own, put there by Tauri's bundler. It names its licences with `--appimage-help`. |
