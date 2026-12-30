# How it is put together

```
src/                  the screens (React, TypeScript, Vite, TanStack Router and Query)
  backend/types.ts    what the screens ask of the rest, and are told: the one contract
src-tauri/            the window (Tauri 2): commands that pass on to a Session
crates/player         playing: sentences ahead, sound out, pause, jump, change of voice, sleep timer
crates/core           text into sentences, the speech engine, word times, voice download
crates/library        what was added to listen to, and the place in it (SQLite)
crates/g2p-fallback   pronunciations for words no dictionary has
crates/ingest         files and web pages in, chapters of plain paragraphs out
crates/cli            `readaloud`: the core and the player without a window
```

Each layer knows only the one below it. The core knows nothing of windows or sound
devices; the player knows nothing of Tauri; the library and `ingest` know none of the
others, and `src-tauri` brings them together; the screens know only `Backend`
(`src/backend/types.ts`), which Tauri answers today and an HTTP server will answer for
the phone.

## From text to sound

1. **Sentences.** `core::text::Passage` cuts a text into paragraphs and sentences
   (`sentencex`), each a range of the original text.
2. **Sounds.** `speech::kokoro::phonemes` turns a sentence into Kokoro's phoneme tokens:
   dictionaries first (`misaki-rs`), and for a word they do not have, a guess from its
   spelling (`g2p-fallback`). Every word keeps its place in the text and in the tokens.
3. **Audio.** `speech::kokoro` runs Kokoro-82M through ONNX Runtime. The model returns the
   audio and how long each token lasts; `timing` turns that into the start and end of
   every word. Silence at the ends is cut to a fixed length. The speed of listening is an
   input of the model: the voice speaks faster and keeps its pitch. Last, each voice is
   brought to the same loudness by a gain that stands beside it in the list of voices, and
   peaks that would go over full scale are held down.
4. **Ahead of the listener.** `core::narrate::Narration` speaks sentences on a thread of
   its own and stays three ahead. `player::Player` keeps the sentence being heard and the
   next one in the sound output, so they join without a gap, and reports which sentence
   is heard and its word times.
5. **The window** marks the sentence and moves the word by its own clock between reports.

**The sleep timer** is the player's (`crates/player/src/sleep.rs`): a web view's timers stop
when its window is hidden. It counts what is heard, by the output's own clock, so a pause and
a wait do not use it up. The sentence after the last one is held back from the output, and
the reading pauses there. In the last minute the output is turned down a little at every
look, by 30 dB in all. The end of a chapter comes without that: nobody knows beforehand when
its last minute begins.

`SpeechEngine` (`core::speech`) is the trait a second engine would implement. Nothing
above it names Kokoro except the code that loads it.

## The library

One file, `library.sqlite`, in the app's local data folder. A document has one or more
chapters, each a plain text with a blank line between paragraphs, and the numbers of the
paragraphs that are headings; how a text is cut into sentences is not kept. The listener's
place is kept as chapter, sentence and the byte where that sentence starts, and on opening
the sentence that has that byte in it wins, so that a later version may cut sentences
otherwise.

- **Reading runs through the chapters.** The player is given the sentences of the whole
  document as one list (`src-tauri/src/opened.rs` counts from the one to the other), so the
  next chapter is ready when the last one ends. The window is only sent the chapter it shows.
- **The place is saved** when a sentence begins, on pause, at the end and when the app closes
  (`src-tauri/src/reading.rs`). The list goes to the window at once when a person changed
  something, and every five seconds at most for mere progress (`shelf.rs`).
- **Files and links are in the list before they have been read.** An entry is `reading`, then
  `ready` or `failed` with the reason. One thread (`src-tauri/src/intake.rs`) reads them in,
  one after another in the order they came. Closing the app does not wait for it, and one that
  was still `reading` then has failed at the next start. A link that failed can be fetched
  again; what was in a file is not kept.
- **The file's version** is SQLite's `user_version`; `crates/library/src/schema.rs` has the
  steps from each version to the next. A file of a newer version is not touched, and a
  damaged one is renamed `library-damaged-1.sqlite` and a new one begun. Where the file
  cannot be used, a library in memory stands in, and the window is told why.
- `read-aloud --check` always uses a library in memory.

## From a file or a link to text

`crates/ingest` knows nothing of the other crates. It takes a file, bytes with a name, a
page's HTML or a link, and gives a `Document`: title, author, language, and chapters of
headings and paragraphs, each a plain string ready for `core::text::Passage`. The content
says what kind of file it is, the name only tells Markdown from plain text.

- **What is not for listening is left out**, by the same rules in every format: pictures
  and their captions, footnotes and their marks, code, formulas set apart, contents and
  copyright pages where the book says what they are. An entry of a list ends as a sentence;
  a table is read row by row. The rules are at the top of `html/blocks.rs`, and what is
  particular to a format at the top of its own file.
- **How things are spoken** (numbers, abbreviations) is not its business.
- **Files are taken as hostile.** `limits.rs` holds the bounds. Nothing is written to disk,
  no entity is expanded, HTML goes through `html/guard.rs` before the parser, a PDF through
  `pdf/bounds.rs`. A panic in a parser becomes `IngestError::Damaged`, which needs the
  release build to unwind: `panic = "abort"` would end the app instead. The thread
  that files are read in on has the stack of a main thread, which is what the hostile files
  were tried with.
- **The bytes of a file** come from the page as the raw body of a call
  (`src-tauri/src/upload.rs`). The window must have `dragDropEnabled` off: otherwise Tauri
  takes the files that are dropped on it, and the page never gets them.
- **A link** is fetched with `Reach::Anywhere` when the person at this computer pasted it
  and with `Reach::Public` when it came from elsewhere: that refuses this computer, the
  home network and link-local addresses at the moment of connecting, redirects included.

What it does well and badly on real documents: [results/ingest.md](results/ingest.md).
`cargo run -p readaloud-ingest --example read -- FILE_OR_LINK` prints what would be read.

## From chapters to MP3 files

`crates/export` knows nothing of the other crates, and the app does not call it yet. It is given
the titles, the texts, who reads and how fast, and asks for the sound of one chapter after
another, in pieces as the engine makes them. One chapter becomes `Title.mp3`, several a folder
`Title` with `01 Chapter.mp3` and so on: numbered files play in order in every player, and
chapter marks inside one file do not.

- **Progress and stopping.** After every piece the caller is told the chapter and how much sound
  has been written, and says whether to go on. A chapter has the ending `.unfinished` until it
  is whole; stopping, or an error, removes only that one.
- **Carrying on.** `.read-aloud.json` in the folder says for each file which text, voice, engine
  and speed it was made from. What fits is kept. What does not is made again, and all of it is
  deleted when the first new chapter is ready, so that one folder never has two voices in it;
  `Export::outdated` says so beforehand, for the window to ask.
- **What is not ours is not touched.** A name that is taken is an error, and so is another
  document of the same title, which is one that has no chapter's text in common with this one.
- **The files** are 96 kbit/s, constant (`src/lame.rs` says why), with ID3v2.3 tags. Speed, size
  and what the rate costs: [results/export.md](results/export.md).
- **LAME is behind the feature `lame`**, on by default. `default-features = false` leaves it out;
  running an export then gives `ExportError::NoMp3`.

## The voices on disk

Downloaded on first run from a pinned commit on Hugging Face (`core::models`): each file
has its size and SHA-256 in the source, a download resumes where it stopped, and a file
that does not match is thrown away. ONNX Runtime itself comes inside the installer
(`scripts/fetch-onnxruntime.mjs` fetches Microsoft's build, checked the same way).

The voices' **samples** come inside the installer too, as twelve WAV files that
`scripts/make-samples.mjs` made with the same engine and brought to one loudness. They need
neither the download nor the engine, and are played through the player's own output: a sample
pauses the reading, and playing stops the sample.

## Where this departs from the brief, and why

| The brief | What is built | Why |
| --- | --- | --- |
| Evaluate sherpa-onnx against ONNX Runtime directly | ONNX Runtime directly (`ort`) | sherpa-onnx leaves out words it has no pronunciation for without saying so, gives no durations (so no word times), and its Kokoro was slower. Figures: [results/speech-engines.md](results/speech-engines.md). |
| espeak-ng is GPL-3.0 | No espeak: dictionaries and a small network | Keeps the whole app Apache-2.0. The cost: a made-up name is a guess, and a very long unknown word loses its end ([open-items.md](open-items.md), item 3). |
| Inference in-process through ONNX Runtime | In-process, but ONNX Runtime is a library file loaded at start, not linked in | The ready-made static builds need Windows 11 and glibc 2.39. Microsoft's own library runs on older systems. |
| GPU or NPU used when present | Processor only | The model is small: a 4-core laptop speaks three to seven times faster than it plays. Reports of CoreML and DirectML giving wrong or slower output for Kokoro were not disproved. To be measured before it is built (item 5). |
| Windows, macOS, Linux | No Intel Macs | ONNX Runtime stopped publishing Intel Mac builds. Apple Silicon only. |
| Audio through the web view (implied) | Played by Rust (`rodio`) | Linux's web view needs GStreamer plugins for audio that an AppImage would have to carry, and one clock for sound and highlight is simpler than two. |

What is not built yet is in the milestones of the README.
