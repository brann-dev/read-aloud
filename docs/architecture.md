# How it is put together

```
src/                  the screens (React, TypeScript, Vite, TanStack Router and Query)
  backend/types.ts    what the screens ask of the rest, and are told: the one contract
  phone/              the contract answered on a phone: the computer's library, its own player
src-tauri/            the window (Tauri 2): commands that pass on to a Session
  src/phones/         the web server for phones in the house
  src/updates.rs      a newer version of the app: when to look, and where it waits
crates/player         playing: sentences ahead, sound out, pause, jump, change of voice, sleep timer
crates/core           text into sentences, the speech engine, word times, voice download, kept speech
crates/library        what was added to listen to, and the place in it (SQLite)
crates/g2p-fallback   pronunciations for words no dictionary has
crates/word-times     when each word is said, found in the sound, for engines that do not tell
crates/ingest         files and web pages in, chapters of plain paragraphs out
crates/export         chapters of sound in, MP3 files out
crates/cli            `readaloud`: the core and the player without a window
crates/helper         `read-aloud-voices`: a program of its own that speaks on a graphics card (audio.cpp)
crates/voices         starts that program, feeds it, and gives its sound to the rest as an engine like any other
```

Each layer knows only the one below it. The core knows nothing of windows or sound
devices; the player knows nothing of Tauri; the library, `ingest` and `export` know none of the
others, and `src-tauri` brings them together; the screens know only `Backend`
(`src/backend/types.ts`), which Tauri answers at the computer and `src/phone/` on a phone.

## From text to sound

1. **Sentences.** `core::text::Passage` cuts a text into paragraphs and sentences
   (`sentencex`), each a range of the original text.
2. **Sounds.** `speech::kokoro::phonemes` turns a sentence into Kokoro's phoneme tokens:
   dictionaries first (`misaki-rs`), and for a word they do not have, a guess from its
   spelling (`g2p-fallback`). Every word keeps its place in the text and in the tokens.
   What we add to that is [below](#how-a-word-is-said).
3. **Audio.** `speech::kokoro` runs Kokoro-82M through ONNX Runtime. The model returns the
   audio and how long each token lasts; `timing` turns that into the start and end of
   every word. Silence at the ends is cut to a fixed length. The speed of listening is an
   input of the model: the voice speaks faster and keeps its pitch. Last, each voice is
   brought to the same loudness by a gain that stands beside it in the list of voices, and
   peaks that would go over full scale are held down.
4. **Ahead of the listener.** `core::narrate::Narration` speaks sentences on a thread of
   its own and stays three ahead, and half a minute of sound. `player::Player` keeps what is
   being heard and what comes next in the sound output, so they join without a break, and
   reports which sentence is heard and its word times.
5. **The window** marks the sentence and moves the word by its own clock between reports.

**The gap between two sentences says what comes** (`core::pauses`), from the end of one sentence's sound
to the start of the next one's, at normal speed:

| The next sentence | Gap |
| --- | --- |
| is in the same paragraph | 0.45 s |
| begins a new paragraph | 0.9 s |
| begins the first paragraph under a heading | 1.1 s |
| begins a heading, or a new chapter with a heading or without | 1.6 s |

- **It is no part of a sentence and nothing of an engine's.** Every engine leaves 0.1 s of quiet before what
  it says and 0.3 s after. The rest is added behind the sentence by whoever puts sentences in a row. So a
  sentence is spoken and kept once, whatever comes after it.
- **It is decided in one place.** `src-tauri/src/opened.rs` cuts a document into its sentences, all chapters
  at once, and asks for the gaps. The player (`Line::pause_after_ms`), a phone's pieces and saved files take
  them from there. A test (`src-tauri/src/gaps.rs`) looks for them in the sound of all three.
- **It counts as the end of the sentence before it**, in every time that is shown or kept: how long a
  sentence is, the time left, the sleep timer. No word's time moves. A pause in it goes on with the rest of
  it, a jump does not wait for it, and another voice or speed says the sentence before it again.
- **At another speed** it is as much shorter or longer as the voice is.
- **What is a heading** the document says itself: `#` in Markdown, `h1` to `h6` in a web page or an e-book,
  Word's styles, and in a PDF what `ingest` takes for one by its letters. A text file has only the lines that
  name a chapter ("CHAPTER I."), and pasted text has none. Where an e-book has a chapter's name as any other
  paragraph, its table of contents tells. A name that is only there is not spoken.

**The first sound comes soon, however long the sentence.** A sentence is made whole wherever
there is time for that, and is then sample for sample what `SpeechEngine::speak` gives. Where
somebody would wait for it, it is handed over in pieces (`speech::Speaking`), and the first is
heard while the second is made.

- **How much time there is** the narration says: 1.5 seconds when there is nothing to hear,
  after Play and after a jump, and later seven tenths of the sound that is ready and not heard
  yet. The pieces grow by themselves that way.
- **How much can be made in it** the engine knows (`kokoro/pace.rs`): it goes by the last three
  things it made, and says three words to nobody when the voices are opened, to have something
  to go by for the first sentence. The work follows the length of the sound, at every speed.
- **Where it is cut** (`kokoro/phonemes.rs`): at the last pause there is time for, which is a
  comma or the like; else at the next one, if that takes less than half as long again; else
  before a word that begins a phrase ("and", "which", "before"); else between two words. No
  piece has less than 50 sounds, about ten words, because Kokoro says fewer in another way than
  it says them in a sentence; so a sentence of up to twenty words is never cut.
- **A sentence that has begun goes on.** On a slow computer the first piece is longer than 1.5
  seconds would give, so long that the next one can be made while it is heard: a longer wait
  before a sentence is better than one in the middle of it.
- **A sentence that is not whole yet** is reported with the words there are and a guess at its
  length, and again with every piece, before that is heard. If the rest is late, the player says
  that it is getting ready, and goes on where it was.
- **A sentence that nobody wants any more is broken off**, also in the middle of the model's work
  (`speech::Stop`, which ends the run in ONNX Runtime), so a jump, another voice or another
  speed waits for nothing. Two are never made at once: they would share the same threads, and
  the one that is waited for would take twice as long.

**The sleep timer** is the player's (`crates/player/src/sleep.rs`): a web view's timers stop
when its window is hidden. It counts what is heard, by the output's own clock, so a pause and
a wait do not use it up. The sentence after the last one is held back from the output, and
the reading pauses there. In the last minute the output is turned down a little at every
look, by 30 dB in all. The end of a chapter comes without that: nobody knows beforehand when
its last minute begins.

`SpeechEngine` (`core::speech`) is the trait that every engine implements. There are three: Kokoro,
[Phonon](#the-second-engine), and [the one for Ming and Qwen](#the-voices-that-ask-for-a-graphics-card)
(`voices::OnCard`). Nothing above them names any of them except the list of what can speak.

**Who speaks first.** One sentence is spoken at a time, whatever speaks: there can be a second engine
open, for a document that is saved in another set of voices, and both take their turn at the processor
(`runtime::turn`). Only those that work on a graphics card do not: they have a rule of their own
([below](#several-sentences-in-one-go)). `core::turns` puts two
others in front of it: `First`, which the player and the phones have, and `Patient`, for what is
saved as files. A patient sentence begins only when nothing has been wanted by the others for a
tenth of a second. One that has begun is given up in the middle, and spoken again later, when
somebody presses Play or a phone asks for a piece (`Turns::give_way`), and whenever the player says
that nothing is heard until the next sentence is there (`Status::Preparing`): ONNX Runtime ends a run
between two steps when it is asked to (`speech::Stop`). An engine in front of another (`First`,
`Patient`, `kept::Keeping`) has to pass on every method of the trait, one with a default of its own
too.

## The second engine

`speech::phonon` is Phonon 31M English, in the runtime that its makers wrote for it, the crate `ptts`, in
plain Rust. It is handed text and no sounds, speaks frame by frame, and tells nothing about what it did.

- **What it is handed.** The same phonemizer as Kokoro's reads the sentence, and `kokoro/written_out.rs`
  writes it out in words from that: figures, dates, prices and short forms as they are said here; the
  person's own words by the letters they were spelled with; and some words that are said two ways in other
  letters ("She red the letter"), since Phonon chooses wrong for one in three of them
  (`kokoro/respelled.rs`). `corrections.txt` is in sounds, which it cannot be given: the names there that it
  says wrong are written in other letters where some were found that it says right ("Neev" for Niamh). Last,
  quotation marks and the like get the form that it was taught with (`ptts::preprocess`), and a dash becomes a
  comma, which it would otherwise read over.
- **What is handed over** is made by `speech::finish` from Phonon's sound, for any engine that knows one pace and
  tells nothing: the speed, the quiet at both ends, the loudness and the times of the words. What is handed to an
  engine in words, `speech::in_words` writes. Both are for the next engine as they are.
- **How it runs** (`phonon/model.rs`). Of `ptts` the single steps are used, and not its interface that
  speaks a whole text on threads of its own: so a sentence can be left off between two frames (80 ms of
  speech), nothing is made that was not asked for, and it takes its turn. The weights are read from the
  file of 8-bit numbers and worked with as 32-bit ones: `ptts` decides when it is *compiled* whether the
  processor has AVX, and an app for every computer would get the slow way for 8 bits; for 32 it looks while
  it runs. A sentence sounds the same every time: the chance in it is always the same one. One that does
  not come to an end is begun again with another, twice at most.
- **Threads and memory.** `ptts` puts the number of its threads into the environment, which is only safe while
  the program has one thread: `phonon::use_threads` is the first thing that `main` does. And it would keep a
  second copy of the weights for every thread that has spoken, for as long as that thread is there, also when
  the engine is closed. That is switched off (`packed_cache::set_budget_mb(0)`).
- **For somebody who waits** a sentence is handed over up to the last word that is certain to be over
  (`WordTimes::so_far`). It is one sound all the same: there is no cut in the voice, as Kokoro's pieces
  have, and if the rest is late, it stops between two words.
- **Speed** is made of the finished sound (`speech/stretch.rs`, WSOLA): pieces of 24 ms laid closer
  together where the waves meet. Phonon's own setting for the pace gets to 1.2 times at best. Twice as fast
  is twice the work for each second that is heard, which `SpeechEngine::work_at` says, so that the pace
  that the app goes by is always that of normal speed.
- **When each word is said** is found in the sound by `crates/word-times`, which knows no engine: it takes
  samples and the words' sounds, and gives times. A network of 75 thousand numbers says how well each sound
  of English fits each hundredth of a second, and of all ways to lay the words along the sentence the one
  that fits best is taken. It was taught with speech by Kokoro, which tells the time of every sound. The next engine
  that does not tell can use it as it is. How exact it is, and what else was tried:
  [results/word-times.md](results/word-times.md).

## How a word is said

In `crates/core/src/speech/kokoro/`, in this order; what comes later wins:

- **The text is made ready** (`prepared.rs`): white space to one space, no accent on a word that is
  only known without. Each letter knows where it was, so the marks on the screen stay right.
- **Our corrections** (`corrections.txt`) stand in the dictionaries, before what these have. The
  file says what may go in: common, wrong until then, and with one way to say it.
- **What is written short** (`short.rs`) is said in full where its neighbours make it certain: St.,
  Mt., Capt., km, Louis XIV, Chapter IX. Numbers, dates and prices are `misaki-rs`'s.
- **Words that are said two ways** (`two_ways.rs`: read, lead, live, close, wind and some thirty
  more) go by rules for each word, over the kinds of word that the tagger finds. No model.
- **The person's own words** (`speech::own_words`), a word and how it sounds in plain spelling
  ("SUR-sha"). `spelled.rs` turns that into sounds: parts that are words are said as words, others
  by their letters, and capitals are the loud part. Phonon gets it as one word in small letters. A word in
  small letters counts however it is written, one with a capital only where the text has one: "Bill" is not
  every bill.

How often it is right: [results/pronunciation.md](results/pronunciation.md).

**The person's list is kept in the library's file** (table `own_word`), not with the settings:
somebody typed it, and settings that cannot be read are begun anew. The page asks for changes to it
(`Session::set_own_word`), and from then on everything says the word so: a sentence that has it and
is being heard or is ready to be is said again. A phone is told that something is said otherwise, and
fetches it anew; the list itself it neither gets nor changes.

**Speech that was made before is not taken for what would be said now.** Two things see to that:

- `READING` in `kokoro/mod.rs` is a number in the engine's id, and goes up with any change of the
  rules or the corrections. A test keeps a digest of how some 600 sentences are said and fails when
  it was forgotten.
- `SpeechEngine::manner` names those of the person's own words that are in a text, and nothing for
  any other. It is in the key of kept speech, in the names of a phone's pieces and, as a
  fingerprint, in the record of a saved chapter: a new word costs only the sentences and chapters
  it is in.

Both hold for every set of voices (below): each has the number in its engine's id, and each is
opened with the person's list (`levels::Given`). Phonon's id has a second number, `MANNER`, for what is done
to a text after the rules, with a test of its own that notices when it was forgotten.

**What holds with Phonon's voices** (Storyteller), of what was measured
([results/pronunciation.md](results/pronunciation.md)):

| | |
| --- | --- |
| Numbers, dates, prices, short forms | As with Kokoro: they are handed over in the same words. |
| The person's own words, and "Hear it" | Said as they were spelled, as Phonon reads that spelling. Which part is the loud one is not told: capitals would be read as letters. |
| Words that are said two ways | By the same rules, for the 31 of them for which other letters were found that Phonon reads right, "read" among them. For the others Phonon goes by its own lights, and is right about most. |
| Names and words in `corrections.txt` | For 80 of them, which it is given in other letters (`kokoro/respelled.txt`). The others Phonon says by its own lights. |
| The other accent | A British voice speaks British by itself. |

## Sets of voices

`voices::levels::all` is the list of what can speak, in the order it is offered: **Standard**, which every
install has; **Storyteller**, Phonon with twelve voices of its own; **Audiobook** (`ming`) and **Characters**
(`qwen`), which need a graphics card; and **Standard in full detail** (its id is `better`), the same Kokoro voices
with all 32 bits of their weights. `core::levels` has what a level is, and those that the processor speaks;
`crates/voices` knows the core and puts the others between them. On the screen they are sets of
voices; in the code they are called levels, and what has to do with them quality, from the time when each was
a better copy of the last. A `Level` has the
files that it needs, the voices it has, whether it tells the times of words, what it needs of the computer
(`Needs`: a processor, or a card with so much memory), what it costs beside
Standard, and how to open it. The rest of the app goes by that and names no engine.
`src-tauri/src/quality.rs` knows which of them are on this computer, and fetches and removes them;
`session/choosing.rs` has another one speak. The flow is in [ux/flows.md](ux/flows.md), section 7.

- **Who reads** (`levels::voice_for`). The settings have the voices that were chosen, the last one first. In
  each level the last of those that it has reads, and where there is none, one of the same kind and accent as
  the voice that was chosen last. A phone keeps such a list of its own and asks the computer by it who reads
  (the command `voice`); pieces that it asks for in a voice of another level are made in the one like it.

- **Changing over.** What was in use speaks until the other engine is open. Then the player is given
  that one, and says the sentence it is at once more, as it does for another voice. For a second or
  two both are in memory. What is chosen while it is still fetched is used as soon as it is here,
  unless something else has been chosen by then.
- **An engine is closed when nobody has it any more** (`Quality::engine` keeps no hold on it), and then
  Linux has to be told to take the memory back (`src/memory.rs`): some 400 MB stayed with the program at
  every change otherwise.
- **A file is thrown away only if its SHA-256 is wrong.** That it cannot be opened can have other reasons,
  such as too little memory, and is no reason to download 326 MB again.
- **Everything that was spoken is named by its engine's id**, beside the manner in which it was said: the
  store of kept speech, the record beside saved MP3 files, and the pieces for phones. So nothing of one
  level is ever taken for the other's.
- **Saving as MP3** stays in the level it was begun in. The library's table `saving` has it, for a start
  after the app was closed in between. If that is not the level in use, its engine is opened for as
  long as the saving takes. A level cannot be removed while a document is still to be saved in it.
- **A phone** is told over its long answer when another level speaks (the event `quality`). It lets the
  piece it plays end and goes on with the new ones, which are cut in the same places and have other
  names: a browser keeps a sound by its name, and its times would not fit.
- **The samples** are recordings that come with the app, for every level: `ID.wav` for Standard,
  `LEVEL-ID.wav` for the others. The one of the level in use is played, in Settings that of any.

**Whether this computer keeps up** goes by the share that the work takes of the time that is listened
to. `core::turns` keeps it for every engine that has spoken since the start, with all that the computer
did beside it. Up to two thirds of the time is "well", up to all of it "just", and more than that "too
slow". A level that has not spoken is estimated from one that has, by the costs in the list. An estimate
is taken to be a quarter off either way: "well" is promised only if it holds then too, and "too slow"
said only where it is that at best. If nothing has spoken for eight seconds yet, opening the settings has
twelve seconds spoken to nobody, when nobody waits for anything.
How good the estimate is: [results/speech-engines.md](results/speech-engines.md).

**When it does not** (`quality/waits.rs`): two waits within five minutes that nobody asked for, with a
level that has no time to spare, and another one here that asks less and would keep up. Then the window is
told which: one with the same voices before one with others.

**A level that needs a graphics card** (`Needs::Card`) is judged otherwise. `voices::cards` starts the helper when
the settings are opened, asks it which cards there are, and says "well", "perhaps" or "no" and why
(`contract::CardFit`). What a processor does says nothing of a card, nor the other way round, so the two are never
estimated from each other; once the level has spoken, what was measured counts. One that cannot run is not fetched.

- **It is got ready before it is used** (`SpeechEngine::get_ready`): when it is chosen, the other one speaks on until
  it is; at a start in the background, so that the app opens as fast as ever.
- **What becomes of it is told unasked** (`levels::News`): that it is being got ready, and that it can say nothing any
  more (`SpeechError::Unavailable`, with what is lacking). `Session::hear_news` then has Standard stand in. The
  player waits for that at the sentence it was at, and so does a phone's piece: nothing is left out, and nobody has
  to press anything. The settings keep the level that was chosen, and the next start tries it.
- **What is saved as MP3** in such a level fails when the card is gone, and can be carried on: files are never made
  in another set than was asked for.

**To add a level**, from another engine too:

1. An entry in `levels::all()`, in `core` or in `voices`: an id that stays, its files with their SHA-256, its voices, its cost
   beside Standard (measured), what a second of it costs at twice the speed, and an `Opener`. An engine
   has to take its turn with the others (`runtime::turn`), and to say the person's own words their way: it
   is given the list, and tells of it in `manner`. One that is handed text gets it from
   `Phonemizer::write`, with the sounds that `word-times` finds the words by, and one that knows one pace
   only has `Finish`.
2. Its name and its one line in `src/words.ts` and its id in `LEVELS` (`src/backend/types.ts`): the type
   check asks for the first, a Rust test for the second.
3. Its samples (`scripts/make-samples.mjs`), and the licence of its files in
   [dependencies.md](dependencies.md) and `scripts/notices.mjs`.

Voices have ids that no other level has, but for one that has the very same voices.

## The voices that ask for a graphics card

Ming (Audiobook) and Qwen3-TTS (Characters) sound more like a person than Kokoro does, and are more work than a
processor can do in time. They are spoken by [audio.cpp](https://github.com/0xShug0/audio.cpp) on a graphics
card, through Vulkan on Windows and Linux and Metal on a Mac. What was measured is in
[results/helper.md](results/helper.md).

```
app  -- crates/voices (OnCard, Speaker) --  pipes  -- crates/helper (read-aloud-voices) --  audio.cpp's library
```

- **A program of its own.** A fault in audio.cpp or in a driver ends the helper and not the app. It ends when its
  input does, so none is left behind.
- **The library** is built by `scripts/build-voices.mjs` from audio.cpp's source at one commit, with these two
  engines only, into `src-tauri/resources/voice-library/`. No file of audio.cpp is changed. One file of ours is
  compiled into it (`scripts/voice-library/ours.cpp`), because audio.cpp cannot be told to stop in the middle
  of a sentence. The helper loads the library while it runs, so it is built and tested without it; the
  feature `engine` is what makes it speak.
- **Where they are** (`voices::levels::Parts`): the helper beside the app's own program, the library in
  `resources/voice-library`. `src-tauri/tauri.voices.conf.json` puts them there. In a build without them the two
  sets say that they need a graphics card, and all else is as ever. While working on the app they are named by
  `READALOUD_VOICES_HELPER` and `READALOUD_VOICES_LIBRARY`.
- **What they say to each other** (`helper::protocol`) is frames over standard input and output: `RAv1`, a
  letter for the kind, a length, and JSON or sound (32 bit floats, 24,000 a second). The app asks for the
  cards, opens a voice file on one, names a voice, and has pieces of text spoken. The sound comes
  while it is made, and each piece has its beginning and its end told, with the number of samples. `Stop` is
  heeded within a stretch of sound, a few hundredths of a second.
- **Two sorts of voice.** Ming's are built into its file and have names. Qwen speaks like a recording of some
  seconds, given with its words. These recordings are in the program (`crates/voices/data/voices`, whose README says
  how each was made); they are nobody's voice.
- **Which card** (`voices::cards`): the one with the most memory of its own. `READALOUD_VOICES_CARD` names another by a part of its name (`"RTX 3090"`), for tests: its number is not the same in every build.
- **What a driver keeps for the next start** is in a folder for each set (Linux; elsewhere the system sees to it). In one
  folder for both, NVIDIA's lost what was added by the second of two helpers.
- **The card's memory** is only held while it is needed. The helper is started for the first sentence, and ends when
  another set is chosen or nothing was made for ten minutes. Before it opens a voice file it looks whether there is
  room for it; where a game has it, it is not tried. If another set of ours has it, which something is being saved
  in, that one leaves when it is done with what it is at.
- **No wait is without an end** (`voices::Patience`): a helper that says nothing for too long is ended.
- **To try it for real**, without the app: `readaloud speak --level ming`, or
  `cargo run --release -p readaloud-voices --example speak`, whose first lines say how. The tests use a stand-in for
  the helper (`crates/voices/stand-in`) and need no card.

### Several sentences in one go

Everything in the app goes by the sentence: the marks, jumping, the store of kept speech, a phone's pieces, the
files. These two read better when they are given more: Ming up to 130 letters, Qwen a paragraph of up to 900
(`voices::feeding`). So whoever has a text read tells the engine with each sentence what comes after it in its
paragraph (`SpeechEngine::begin_among`), and gets that one sentence back, as from any other engine. The others take
no notice of the rest.

- **A run** (`voices/src/run.rs`) is the sentence that was asked for with as many after it as go together. A thread
  collects its sound as the helper makes it. A jump into the middle of a paragraph is a sentence that is in no run,
  and begins one there. "Hear it" and a sample are runs of one sentence.
- **Where a sentence ends** the words' times tell: [`word-times`](#the-second-engine) lays the words of the whole run
  along the sound, and a sentence is over as soon as the first word of the next one is certain. The cut is the
  middle of the quietest place between the two words (`voices/src/cut.rs`).
- **The gap is the app's, not the engine's.** What is quiet at either side of a cut is cut down or filled up to the
  0.1 and 0.3 s of every sentence (`speech::finish`), and `core::pauses` adds the rest.
- **Whoever waits hears the first sentence while the rest is made**: up to the last word that is certain, as soon as
  there are 1.2 seconds of it. On a card that makes less in a second than is heard in one, as much later as it takes
  not to stop in the middle of the sentence.
- **Words that are left out**, which happens to Ming, show in the words' times: there is no room for them in the sound.
  Two words in a row that would have taken less than 22 ms for each of their sounds were not said. Then the sentence,
  or that piece of a long one, is asked for in another `take`, twice at most, and the one that lacks the least is
  used (`voices/src/taking.rs`); not where some of it was heard already, or where somebody would have to wait for it.
- **What is kept** is the sentence, under the name it always had. Its sound is a fair one for that sentence whatever
  run it came from. A run does not go on into sentences that are kept already.
- **One run is made at a time.** The last three are remembered, so another speed or a jump back has its sentence at
  once. A sentence that is in none of them begins a new run, and the one that is still being made is left off, but
  only when nobody is in the middle of a sentence of it. What is saved as files (`Patient`) waits until the engine is
  at rest (`SpeechEngine::is_at_rest`), so that it never cuts short a paragraph that somebody listens to.
- **How fast it is** it says itself (`SpeechEngine::pace`): how long somebody waited for a sentence tells nothing, when
  it was made with the one before.
- **A helper that dies** is started again and the sentence is asked for once more, if nothing of it was heard yet; the
  second time in a row the engine gives up.

## The library

One file, `library.sqlite`, in the app's local data folder. A document has one or more
chapters, each a plain text with a blank line between paragraphs, and the numbers of the
paragraphs that are headings; how a text is cut into sentences is not kept. The listener's
place is kept as chapter, sentence and the byte where that sentence starts, and on opening
the sentence that has that byte in it wins, so that a later version may cut sentences
otherwise. Beside each chapter stands a guess at how long it takes to say, with its gaps. It is made
anew when the document is opened, since a later version may guess otherwise too.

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

## Listening on a phone

A small web server in the app (`src-tauri/src/phones.rs`) shows a phone's browser the app's own
screens, out of the program itself. It is off until a person turns it on under "Listen on my
phone", and what was chosen holds for the next start.

**The phone plays, the computer speaks.** The page has one `<audio>` element and plays a row of
short whole WAV files, giving it the next one in the moment the last one ends: that is what
phones allow with the screen off. `src/phone/player.ts` has the rules it goes by.

- **Pieces** (`phones/pieces/cut.rs`) are whole paragraphs, joined until each is some eight
  seconds long at twice the speed, because Android takes a file of five seconds for a passing
  sound. A paragraph of more than half a minute is cut between two sentences. The cut goes by
  guessed lengths, so it is the same for every voice and speed.
- **A piece that is not ready is waited for, never refused:** iPhones ask over and over for a
  sound that was refused. One that cannot be spoken is a short silence, and why is in the
  answer about its times. Playing from the middle of a piece asks for a file that begins there.
- **The times** of every sentence and word come with a piece, so the marks move as at the
  computer, by the audio element's own clock.
- **Ahead of the listener** the computer makes the next five pieces. What somebody waits for
  comes first, whoever it is, and a sentence of a piece that is not wanted now is broken off.
- **What was spoken is kept** (`core::kept`): a file for each sentence in the app's cache folder,
  named by a hash of the text, how its words are said, the voice, the speed, the engine and the
  app's version; 512 MB at most, and what was used longest ago goes first. `kept::Keeping` is a
  `SpeechEngine` in front of another. The phones and what is saved as files have it, with one store
  for both (`Session::kept`); the player here does not. A sentence that was cut because somebody
  waited for it is not kept: the next listener may have no hurry.

**What is whose.** The library, with the place in every document, is the computer's; a phone
asks the same commands as the window (`phones/commands.rs`) and is told of changes over one long
answer (server-sent events). What is playing, the voice, the speed and the sleep timer are each
device's own. Where one of them stops the other carries on: each tells the library of every
sentence it has come to, and the other moves its place there unless it is reading that very
document aloud.

**Who gets in.** The house is taken for an unfriendly place.

- Only private and link-local IPv4 addresses are answered at all; the listener has no IPv6.
- `Host` must be the address that was connected to, so that no page on the internet can use a
  name of its own to get here, and whatever changes something must name our page in `Origin`.
- A phone is let in with a code from the computer's screen: 128 random bits, after the `#` of
  the address, where no request carries them. It is good once, for ten minutes, and for no more
  than five wrong tries. It is made only when somebody looks at that page.
- For it the phone gets a cookie of 256 random bits (`HttpOnly`, `SameSite=Strict`). The computer
  keeps its SHA-256 in `phones.json`, compares in constant time, and can forget each phone.
- Without the cookie there are only the screens' own files, by the names a build gives them, and
  the exchange of the code. With it there are the commands, the pieces by names that mean nothing
  and end with the app, and the voices' samples. No other file has an address.
- Bounds: 64 connections, 16 from one address, 16 KB of headers, 64 KB for a command (a text
  40 MB, a file 256 MB, one of these at a time), and a time for everything. A connection on which
  nobody was let in ends after a minute.
- **A refusal arrives whole** (`phones/linger.rs`). Most requests are refused by their headers,
  while the body is still being sent. A connection closed with something unread in it is cut off,
  and on some systems that takes the answer with it. So only the computer's side is closed at
  first, and what still comes is thrown away: for ten seconds and 16 MB at most.
- A link added on a phone is fetched with `Reach::Public`, for good: the library keeps which
  device it came from, and trying it again at the computer does not open the house to it.
- Every answer forbids the page anything but its own files and connections
  (`Content-Security-Policy`). The browser keeps the sound for an hour, and no other answer.
- There is no HTTPS inside a house without a certificate that every phone would have to be given:
  whoever can listen in on the Wi-Fi itself can read along and take the cookie.

**The address** is the one the system would send from (`phones/home.rs`), asked of it without a
package and without sending anything. The port is 14350, or the next free one, and stays the same.

For trying it, `READALOUD_PHONES_LISTEN=127.0.0.1` has it answer this computer only.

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
- **Files are taken as hostile.** `limits.rs` holds the bounds. Nothing out of them is written
  to disk, no entity is expanded, HTML goes through `html/guard.rs` before the parser, a PDF through
  `pdf/bounds.rs`. A panic in a parser becomes `IngestError::Damaged`, which needs the
  release build to unwind: `panic = "abort"` would end the app instead. The thread
  that files are read in on has the stack of a main thread, which is what the hostile files
  were tried with.
- **The bytes of a file** come from the page as the raw body of a call
  (`src-tauri/src/upload.rs`), and wait for their turn in the app's cache folder when they are
  more than 1 MB. The window must have `dragDropEnabled` off: otherwise Tauri takes the files
  that are dropped on it, and the page never gets them.
- **A link** is fetched with `Reach::Anywhere` when the person at this computer pasted it
  and with `Reach::Public` when it came from a phone: that refuses this computer, the
  home network and link-local addresses at the moment of connecting, redirects included.

What it does well and badly on real documents: [results/ingest.md](results/ingest.md).
`cargo run -p readaloud-ingest --example read -- FILE_OR_LINK` prints what would be read.

## From chapters to MP3 files

`crates/export` knows nothing of the other crates. It is given the titles, the texts, who reads and how fast, and asks for the sound of one chapter after
another, in pieces as the engine makes them. One chapter becomes `Title.mp3`, several a folder
`Title` with `01 Chapter.mp3` and so on: numbered files play in order in every player, and
chapter marks inside one file do not.

- **Progress and stopping.** After every piece the caller is told the chapter and how much sound
  has been written, and says whether to go on. A chapter has the ending `.unfinished` until it
  is whole; stopping, or an error, removes only that one.
- **Carrying on.** `.read-aloud.json` in the folder says for each file which text, voice, engine
  and speed it was made from, and a fingerprint of the person's own words in it. What fits is kept.
  What does not is made again, and all of it is deleted when the first new chapter is ready, so that one
  folder never has two voices in it; where only words are said otherwise, each chapter is replaced when
  its new one is there. `Export::outdated` says so beforehand, for the window to ask. Files that are
  finished are not made again by themselves.
- **What is not ours is not touched.** A name that is taken is an error, and so is another
  document of the same title, which is one that has no chapter's text in common with this one.
- **The files** are 96 kbit/s, constant (`src/lame.rs` says why), with ID3v2.3 tags. Speed, size
  and what the rate costs: [results/export.md](results/export.md).
- **LAME is behind the feature `lame`**, on by default. `default-features = false` leaves it out;
  running an export then gives `ExportError::NoMp3`.

**In the app** (`src-tauri/src/savings.rs`; the flow is in [ux/flows.md](ux/flows.md), section 5)
one thread saves one document after another, in the order they were asked for.

- **The voice and its quality** are those that were chosen when it was asked for, and stay that. **The speed** is
  always normal: a player of files has a speed of its own. The gaps between sentences are those of the
  player, and the one before a new chapter is at the end of the file before it. Files that were made when
  the gaps were others are not made again.
- **A chapter without a word in it** does not become a file, and a sentence that cannot be spoken is
  left out. Three in a row end it, as they end the reading.
- **What is remembered** is in the library's table `saving`, one row for each document: the title it
  had, the folder, the voice, how many chapters are whole, and whether it is wanted, stopped, has
  failed or is there. It goes with the document. What is wanted when the app starts carries on once
  the voices are open. What there is of it, the folder itself says, so nothing is lost if the row is
  behind. The folder that was chosen last is in the settings.
- **After a stop** in the middle of a chapter its sentences are still in the store of kept speech,
  and only the MP3 is written again. In a chapter longer than the store holds, three hours, they
  are spoken again too.
- **Stopping, removing the document and closing the app** end the sentence that is being spoken, so
  none of them waits for one.
- **Two copies of the app** would undo each other's files: the one that saves holds a lock on
  `saving.lock` in the cache folder, and the other one's documents wait.
- **The time left** is guessed from how long the last few minutes of speech took, with what was
  listened to meanwhile. Before it has begun, the guess is by all that this computer has spoken
  since the app was started, and there is none until that is eight seconds.
- **The page never names a place on the disk.** The folder window is opened by the Rust side
  (`choose_saving_folder`), which keeps what was chosen; the page is told its name to show it. The
  plugin behind it has commands for pages too, and `src-tauri/capabilities/default.json` allows none
  of them.
- **Show in folder** (`src-tauri/src/show.rs`) asks Explorer, the Finder, or on Linux whatever keeps
  the desktops' agreement on it (`org.freedesktop.FileManager1`); where nothing does, the folder is
  opened without a mark.
- On a phone there is none of it: `Backend.saver` is null there, and `phones/commands.rs` has no such
  command.

## A newer version of the app

`src-tauri/src/updates.rs`, on Tauri's own updater plugin. The page has none of the plugin's
commands (`capabilities/`): it can ask for a look and for the restart, and nothing else.

- **When.** Five seconds after a start, if the last look is a day old. A look that reached nobody
  does not count; one that was answered does, whatever the answer. `update.json` beside the
  settings has the time. "Check for updates" always looks.
- **What it trusts.** `latest.json` is not signed and is taken for a rumour. The file it names
  counts only with a signature by our key, which also says for which version it was made
  (`requireSignedVersion`): an old build that is offered under a new number is refused, and a
  version that is not newer is no update.
- **Where it waits.** In the app's cache folder, with the answer it was announced in, until the
  person presses the button, also through several starts. A release that is withdrawn meanwhile is
  dropped at the next look, if an older one with its `latest.json` is then the latest. The signature is held against it again
  when it is put in place.
- **How it is put in place**, by how this copy was installed (Tauri writes that into the program
  as it packs it):

| Installed as | A newer version |
| --- | --- |
| AppImage | takes the place of the file that was started, and is started. The person must be able to write in that folder. |
| Windows installer | is the installer, run with a progress bar and no questions. It closes the app, installs for this person only as before, and starts it. |
| Mac application | takes the place of the application in one step; macOS asks for an administrator where the folder is not the person's own. |
| `.deb` | is not fetched. The app says that it is out and shows the page. The plugin would ask for the administrator's password and hand it to `dpkg`; if that fails it asks for it once more in a window of its own. A program that reads aloud should not teach anybody to answer that. |
| not installed | is not looked for: while working on the app, and with `--check`. |

- **What cannot be put in place** (a folder that only an administrator may write in, an application
  that runs from its `.dmg`) becomes the same line as for the `.deb`, with the reason.
- **On Windows the plugin ends the program itself**, past the usual end. What that end has to do,
  such as keeping the place in the text, is in `close_down`, and is done both ways.
- **`latest.json`** is written by `scripts/latest-json.mjs` in the Build workflow, from the three
  systems' files. It holds every signature against the public key first, and refuses a release that
  lacks a system or was signed for another version than its tag.
- **The key is only there for the packing**, in a step of its own after everything was compiled, and
  `bundle.createUpdaterArtifacts` in a file of its own (`tauri.updates.conf.json`): with it on,
  Tauri refuses to pack without the key.

## The licences

`src-tauri/resources/licences.txt` has the licence of the app, of LAME, of the voices and other data, and
of every package, with the texts and copyright lines that the packages carry, each text once. It is
made by `scripts/notices.mjs` and kept in the repository: so it is the same in the installers of
all systems, and a change in it is seen like any other. CI fails when it is out of date, and when a
package has no text.

- **In the installers** it is beside the app's other files (`resources/licences.txt`), and on Linux
  also where Debian looks for it, `/usr/share/doc/read-aloud/copyright`, in the `.deb` and in the AppImage.
- **In the app** the command `licences` puts ONNX Runtime's own two files behind it, and the page shows
  the whole as text, on a phone too.

## The voices on disk

Downloaded on first run from a pinned commit on Hugging Face (`core::models`): each file
has its size and SHA-256 in the source, a download resumes where it stopped, and a file
that does not match is thrown away. ONNX Runtime itself comes inside the installer
(`scripts/fetch-onnxruntime.mjs` fetches Microsoft's build, checked the same way).

The voices' **samples** come inside the installer too, as twelve WAV files for each set
that `scripts/make-samples.mjs` made with the same engines and brought to one loudness. They need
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
| Audio through the web view (implied) | At the computer, played by Rust (`rodio`) | Linux's web view needs GStreamer plugins for audio that an AppImage would have to carry, and one clock for sound and highlight is simpler than two. |

What is not built yet is in the milestones of the README.
