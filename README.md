# Read Aloud

Turns text into narrated audio on your own computer, with the words lit as they are
spoken. No account, no cloud, nothing about you or your documents leaves the device
([what goes online, and when](docs/privacy.md)). Windows, macOS and Linux.

Version 0.3.0 is the newest release. What works: paste a text and hear it, with the sentence and the
word marked as they are spoken; pause, jump to any sentence, change the voice and the speed.
The library, the text and the player are on the screen together: a library that keeps every
text with the place you were at; files (EPUB, PDF, Word, Markdown, plain text) and links read
into it; samples of the voices; a sleep timer. A name or a word that is said wrong can be written down the way it
sounds, in Settings, and is said so everywhere. Anything in the library can be saved as MP3 files
for a phone or a music player. A phone on the same Wi-Fi can be let in with a code, and shows the
same library and plays it. The voices (99 MB) download on first start. More sets of voices can be had
under Sets of voices in Settings: Storyteller (68 MB), twelve other voices that read as if they told a story;
Audiobook (1.7 GB) and Characters (2.7 GB), the most like people, for a computer with a graphics card; and
the first ones in full detail (326 MB), for a computer that keeps up with them. The app
looks for a newer version of itself once a day, and replaces itself with it at the press of a button.

| Milestone | |
| --- | --- |
| 1. Paste text, hear it, from installers built by CI | built; each installer is installed and tried by the Build workflow, and is in its run to download |
| 2. Library, voice picker with samples, the whole first-run flow | built, with the speed of reading and the sleep timer |
| 3. EPUB and web articles | built |
| 4. Listening on a phone | built; the owner's phone got in and played ([what is still to try](docs/open-items.md), item 14) |
| 5. PDF and Word, auto-update, export | PDF and Word are read in like the others; saving as MP3 is built, and tried on Linux ([what to try elsewhere](docs/open-items.md), item 21); the app updates itself from the releases here, tried on Linux only ([open items](docs/open-items.md), item 31) |

The installers are in the [newest release](https://github.com/brann-dev/read-aloud/releases/latest);
[docs/install.md](docs/install.md) says what each system asks when one is opened.

## Working on it

Rust (the version in `rust-toolchain.toml`, which `rustup` installs by itself) and Node 22
or newer. On Linux also what Tauri builds against (`webkit2gtk-4.1`, `libayatana-appindicator`,
`librsvg`) and ALSA's headers.

| | |
| --- | --- |
| `npm ci` | The packages for the screens, from the lockfile, no install scripts run. |
| `node scripts/fetch-onnxruntime.mjs` | ONNX Runtime for this computer, once (checked against a pinned SHA-256). |
| `node scripts/build-voices.mjs`, then `cargo build --release -p readaloud-helper --features engine` | What speaks on a graphics card: audio.cpp's library (ten minutes, once; it needs CMake, Ninja, a C++ compiler and the Vulkan SDK) and the program that loads it. Without them the app works, and the two sets say that they need a graphics card. |
| `npm run tauri dev` | The app from its sources, reloading as they change. A phone is shown the screens of the last `npm run build`. With `READALOUD_PHONES_LISTEN=127.0.0.1` in front, "Listen on my phone" answers this computer only: for trying it with a browser here. For the voices of a graphics card it is told where they are: `READALOUD_VOICES_HELPER` names the program, `READALOUD_VOICES_LIBRARY` the folder `src-tauri/resources/voice-library`, and `READALOUD_VOICES_CARD` the number of the card to use, where there are several. |
| `npm run dev` | The screens alone in a browser at `127.0.0.1:1420`, on a made-up backend. `?fake=` in the address forces a state: `ready`, `slow`, `offline`, `interrupted`, `no-space`, `damaged`, `other`, `no-speakers`, `library` (something of every sort in it), `desk` (the library of the wireframes), `saving` (with `desk`: a book is being saved as MP3), a reason why files and links cannot be read in, `phone` (the screens as on a phone), `storyteller`, `ming`, `qwen` or `better` (with `desk`: that set of voices is in use), or several with commas; `src/backend/fake.ts` lists them all. |
| `npm run tauri build` | The installer for this system, in `target/release/bundle`. `-- --no-bundle` for the program alone. With `-- --config src-tauri/tauri.voices.conf.json` it has the voices of a graphics card in it: the program is copied to `src-tauri/binaries/read-aloud-voices-TARGET` before that (`TARGET` as in `rustc -vV`, with `.exe` behind it on Windows). |
| `npm run check` | Typecheck and tests of the screens. |
| `read-aloud --check FILE` | The built app tries itself as a first run goes (its page comes up, it downloads its voices, it plays a sentence **aloud**), writes what it found to FILE and ends with 0 if all of it worked. The line "graphics card:" says what the program answered that speaks on one, which counts for nothing here. The Build workflow does this with each installer it has just installed. |
| `cargo test --workspace` | The Rust tests. They need neither the voices nor a sound device. |
| `node scripts/make-samples.mjs` | Makes the voices' samples that come with the app again (`src-tauri/resources/samples`), in every set or in those named behind it (`storyteller`): after a change to how the engine speaks. Files only, nothing is played. Those of `ming` and `qwen` need a graphics card. |
| `node scripts/notices.mjs` | Writes `src-tauri/resources/licences.txt` again, the licences that every installer carries and the app shows: **after any change of a dependency**. |
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `node scripts/check-licences.mjs`, `node scripts/notices.mjs --check` | What CI also runs. |

### Giving out a version

1. Set the version in `Cargo.toml` (`[workspace.package]`) and in `package.json`, run
   `cargo check` and `npm install --package-lock-only` for the two lockfiles, and commit.
2. Tag that commit `v` and the version, and push the tag. The Build workflow makes the
   installers, signs them for the apps that are installed already, and drafts a release.
3. Look at the draft and publish it. From then on the apps find it. A draft, and a release marked
   as a pre-release, is found by none.

The key for the signatures is the repository's secret `TAURI_SIGNING_PRIVATE_KEY`; its public
half is in `src-tauri/tauri.conf.json`. **An app takes nothing that was not signed with it: if it
is lost, everybody has to install the next version by hand.** `npm run tauri build` here needs
no key and signs nothing.

### Without a window

How soon Play sounds while something is saved, with the real voices and without a sound:
`cargo test --release -p readaloud-app --lib -- --ignored --nocapture how_soon`, with
`READALOUD_MODELS` naming the folder of the voices (`vendor/models`) and `READALOUD_ONNXRUNTIME`
the library file in `src-tauri/resources/onnxruntime`.

The core without a window, `cargo run --release -p readaloud-cli --` and then:

| | |
| --- | --- |
| `fetch` | Downloads the voices into `vendor/models`; `fetch storyteller`, `ming`, `qwen` or `better` that set of them too. |
| `speak --out out.wav "Some text."` | Speaks to a WAV file, with the app's gaps between sentences and paragraphs, and says how fast it was and how loud the voice is. `--voice ID`, `--level storyteller`, `ming`, `qwen` or `better` for another set of voices (also with `play` and `wait`), `--speed N` (0.8, 1, 1.2, 1.5, 1.75 or 2), `--words` for the time of every word, `--loudness DB` to bring the file to a loudness, `--file` for a text file. |
| `sounds "Some text."` | How every word would be said, in the letters of the voices' dictionaries (A as in "say", I as in "sky"). `--british`, `--like WORD=SAID` for a word written as it sounds, `--file` for a text file. Needs no voices. |
| `speak --pieces …` | The same, cut as for somebody who has just pressed Play, and says when each piece was there. |
| `play "Some text."` | Through the speakers, as the app does. |
| `wait --file FILE` | How long somebody would wait from Play to the first sound, for each sentence, and after three quick skips over the longest one (`scripts/long-sentences.txt` has some). Nothing is heard. |
| `voices` | Lists them, with `--level` those of another set. |

On Linux with PipeWire, `scripts/dev/hidden-app.sh` runs the built app in a display of
its own with its sound going to a file: for trying it without seeing or hearing it.
`scripts/dev/shots.sh FOLDER` takes pictures of the screens in every state, light and dark, as
wide as a window and as a phone, from a running `npm run dev` (its address in `APP`).

## What is where

| | |
| --- | --- |
| `src/` | The screens: React, TypeScript, TanStack Router and Query. `src/backend/types.ts` is their contract with the rest; `src/phone/` answers it on a phone, with a player of its own. |
| `src-tauri/` | The window (Tauri 2) and the commands the screens call. `src/phones/` in it is the web server for phones. |
| `crates/core` | Text into sentences, the two speech engines that run on the processor, word times, the download of the voices, preparing sentences ahead, keeping what was spoken. |
| `crates/player` | Playing: sound out, pause, jump, change of voice, sleep timer. |
| `crates/library` | What was added to listen to, and the place in it, in one SQLite file. |
| `crates/g2p-fallback` | Pronunciations for words no dictionary has: a small network in plain Rust. |
| `crates/voices` | The voices that need a graphics card, as sets like the others: which card, several sentences in one go, and the program that does the work. |
| `crates/helper` | That program, `read-aloud-voices`. It loads audio.cpp's library, and is no part of the app's own process. |
| `crates/word-times` | When each word is said, found in the sound, for an engine that does not tell: a small network and a search, in plain Rust. |
| `crates/ingest` | Files and web pages into text to read: plain text, Markdown, EPUB, Word, PDF, web articles. |
| `crates/export` | Narration written to MP3 files: names, tags, carrying on where it stopped. |
| `crates/cli` | `readaloud`, the core and the player on the command line. |
| `scripts/` | What a build fetches and checks; `latest-json.mjs` writes the file by which the apps find a new version; `notices/` has the licence texts that packages leave out; `bench/` for the engine comparison. |
| `.github/workflows/` | `check.yml` on every push; `build.yml` builds the three installers when asked, or for a `v` tag. |

More: [how it is put together](docs/architecture.md), [what it is built from](docs/dependencies.md), [what goes online](docs/privacy.md),
what was measured ([the engines](docs/results/speech-engines.md), [those on a graphics card](docs/results/helper.md), [when each word is said](docs/results/word-times.md), [how words are said](docs/results/pronunciation.md), [the installers](docs/results/installers.md), [saving as MP3](docs/results/export.md)), [what is open](docs/open-items.md),
[the flows](docs/ux/flows.md) and [wireframes](docs/ux/wireframes/).

Licence: Apache-2.0. The app has LAME in it, under the LGPL: [what that asks of a copy that is passed
on](docs/dependencies.md#lame-and-the-lgpl).
