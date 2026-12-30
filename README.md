# Read Aloud

Turns text into narrated audio on your own computer, with the words lit as they are
spoken. No account, no cloud, nothing leaves the device. Windows, macOS and Linux.

It is being built. What works today: paste a text and hear it, with the sentence and the
word marked as they are spoken; pause, jump to any sentence, change the voice. The voices
(99 MB) download on first start. Built behind the screens, and waiting for the new ones,
which are in progress on a branch: a library that keeps every text with the place you were
at; files (EPUB, PDF, Word, Markdown, plain text) and links read into it; the speed of
reading; samples of the voices; a sleep timer.

| Milestone | |
| --- | --- |
| 1. Paste text, hear it, from installers built by CI | built; each installer is installed and tried by the Build workflow, and is in its run to download |
| 2. Library, voice picker with samples, the whole first-run flow | built behind the screens, with the speed of reading and the sleep timer; the screens are in progress on a branch |
| 3. EPUB and web articles | built behind the screens; the screens are in progress on the same branch |
| 4. Listening on a phone | not started |
| 5. PDF and Word, auto-update, export | PDF and Word are read in like the others; auto-update and export are not started |

To install a build: [docs/install.md](docs/install.md).

## Working on it

Rust (the version in `rust-toolchain.toml`, which `rustup` installs by itself) and Node 22
or newer. On Linux also what Tauri builds against (`webkit2gtk-4.1`, `libayatana-appindicator`,
`librsvg`) and ALSA's headers.

| | |
| --- | --- |
| `npm ci` | The packages for the screens, from the lockfile, no install scripts run. |
| `node scripts/fetch-onnxruntime.mjs` | ONNX Runtime for this computer, once (checked against a pinned SHA-256). |
| `npm run tauri dev` | The app from its sources, reloading as they change. |
| `npm run dev` | The screens alone in a browser at `127.0.0.1:1420`, on a made-up backend. `?fake=` in the address forces a state: `ready`, `slow`, `offline`, `interrupted`, `no-space`, `damaged`, `other`, `no-speakers`, `library` (something of every sort in it), a reason why files and links cannot be read in (`src/backend/fake.ts` lists them), or several with commas. |
| `npm run tauri build` | The installer for this system, in `target/release/bundle`. `-- --no-bundle` for the program alone. |
| `npm run check` | Typecheck and tests of the screens. |
| `read-aloud --check FILE` | The built app tries itself as a first run goes (its page comes up, it downloads its voices, it plays a sentence **aloud**), writes what it found to FILE and ends with 0 if all of it worked. The Build workflow does this with each installer it has just installed. |
| `cargo test --workspace` | The Rust tests. They need neither the voices nor a sound device. |
| `node scripts/make-samples.mjs` | Makes the voices' samples that come with the app again (`src-tauri/resources/samples`): after a change to how the engine speaks. Files only, nothing is played. |
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `node scripts/check-licences.mjs` | What CI also runs. |

The core without a window, `cargo run --release -p readaloud-cli --` and then:

| | |
| --- | --- |
| `fetch` | Downloads the voices into `vendor/models`. |
| `speak --out out.wav "Some text."` | Speaks to a WAV file and says how fast it was and how loud the voice is. `--voice ID`, `--speed N` (0.8, 1, 1.2, 1.5, 1.75 or 2), `--words` for the time of every word, `--loudness DB` to bring the file to a loudness, `--file` for a text file. |
| `play "Some text."` | Through the speakers, as the app does. |
| `voices` | Lists them. |

On Linux with PipeWire, `scripts/dev/hidden-app.sh` runs the built app in a display of
its own with its sound going to a file: for trying it without seeing or hearing it.

## What is where

| | |
| --- | --- |
| `src/` | The screens: React, TypeScript, TanStack Router and Query. `src/backend/types.ts` is their contract with the rest. |
| `src-tauri/` | The window (Tauri 2) and the commands the screens call. |
| `crates/core` | Text into sentences, the speech engine, word times, the download of the voices, preparing sentences ahead. |
| `crates/player` | Playing: sound out, pause, jump, change of voice, sleep timer. |
| `crates/library` | What was added to listen to, and the place in it, in one SQLite file. |
| `crates/g2p-fallback` | Pronunciations for words no dictionary has: a small network in plain Rust. |
| `crates/ingest` | Files and web pages into text to read: plain text, Markdown, EPUB, Word, PDF, web articles. |
| `crates/export` | Narration written to MP3 files: names, tags, carrying on where it stopped. Not yet called by the app. |
| `crates/cli` | `readaloud`, the core and the player on the command line. |
| `scripts/` | What a build fetches and checks; `bench/` for the engine comparison. |
| `.github/workflows/` | `check.yml` on every push; `build.yml` builds the three installers when asked, or for a `v` tag. |

More: [how it is put together](docs/architecture.md), [what it is built from](docs/dependencies.md),
what was measured ([the engines](docs/results/speech-engines.md), [the installers](docs/results/installers.md)), [what is open](docs/open-items.md),
[the flows](docs/ux/flows.md) and [wireframes](docs/ux/wireframes/).

Licence: Apache-2.0.
