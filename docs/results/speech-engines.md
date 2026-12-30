# Speech engines: what was measured

On a Ryzen 7 7800X3D held to 4 threads (`taskset -c 0-3`), a 12-sentence page of prose
(`scripts/page.txt`, about 75 s of speech), 2026-12-29. **Real-time factor** is work
divided by audio: 0.25 means four seconds of speech for one of work. "Half" and "a third"
are the same four threads held to 200% and 130% of a core, to stand in for a slower laptop.

| Engine | File | Full | Half | A third | First sentence (6.8 s long) | Memory |
| --- | --- | --- | --- | --- | --- | --- |
| **Kokoro 82M v1.0, 8-bit (in use: Standard)** | 92 MB | 0.136 | 0.275 | 0.429 | 0.9 s / 1.8 s / 2.9 s | 587 MB |
| **Kokoro 82M v1.0, 32-bit (in use: Standard in full detail)** | 326 MB | 0.163 | 0.327 | 0.523 | 1.1 s / 2.1 s / 3.5 s | 800 MB |
| Kokoro-Turbo (another vocoder), 32-bit | 393 MB | 0.043 | 0.086 | 0.136 | 0.3 s / 0.6 s / 0.9 s | 639 MB |
| **Phonon 31M (in use: [Storyteller](#storyteller))** | 65 MB | 0.067 | 0.142 | 0.218 | 0.4 s / 0.8 s / 1.3 s | 260 to 290 MB |
| Supertonic 3 through sherpa-onnx | 122 MB | 0.107 | | | 0.8 s | 398 MB |
| Pocket TTS through sherpa-onnx, 8-bit | 93 MB | 0.285 | | | 1.4 s | 637 MB |
| Kokoro through sherpa-onnx, 32-bit / 8-bit | | 0.217 / 0.666 | | | | 722 / 555 MB |

- **On GitHub's build machines** (the app's engine, the same page, 2026-12-29): Linux and
  Windows, each one core of a Xeon Platinum 8573C running two threads, **0.62 and 0.65**,
  first sentence after 3.8 s and 4.0 s; macOS on an Apple M2 Pro (virtual, 5 processors), 0.18, first sentence after 1.2 s. One such core is
  well below the four-core laptop this is meant for, and is the slowest this has run on:
  it speaks faster than it is heard, and that is so at every speed (see the work, below).
- **The app's own engine matches Python on the same file**: 0.137 from Rust, 0.137 from
  `onnxruntime` in Python.
- **Threads.** 4 threads on 4 cores 0.137; 2 threads 0.218; 4 threads on 2 cores that run
  two threads each 0.222 (as fast as 2); 4 threads on 2 single-thread cores 0.364; 8 on 8
  cores 0.104. Hence the rule: as many as the computer runs at once, four at most.
- **The work follows the length of the audio**, at every speed and for pieces of every size:
  0.13 to 0.16 of it for 10 to 380 sounds at 1×, 1.5× and 2×, and 0.66 to 0.67 at the three
  speeds on this computer held to one thread and 64% of a core ("slow" below). The voice keeps
  up while that is less than 1. (2026-12-29)
- **From Play to the first sound** (2026-12-29, `readaloud wait`, with other work going on), for
  sentences of 11, 35, 64 and 117 words: 0.4, 1.5, 1.5 and 1.5 s; slow, 1.7, 2.1, 3.0 and 2.5 s.
  Made whole, the longest takes 5.5 s, and 20 s slow. After three quick skips over it the next
  one, of 32 words, is heard as soon as after Play: 1.3 s, and 2.4 s slow.
  In the app's own window, out of sight, the one of 117 words was heard 1.4 s after Play, and
  its 34.8 s had no silence over 0.51 s.
- **Told to stop, the model ends** within 0.04 s, wherever it is. Beside another sentence on the
  same four cores one takes 2.3 times as long. (2026-12-29)
- **A few words alone are said in another way** than in their sentence (596 pieces, three
  voices, 2026-12-29). Medians: under 15 sounds take 1.8 times as long before a cut, and are 3
  semitones higher and 5 dB louder after one; 20 to 40 sounds after a cut are 1 to 2 semitones
  and 2 to 4 dB over; from 50 on it is a semitone at most and under 2 dB, and the length is
  within 6% at a pause, and up to 16% more before a cut where nobody pauses.
- **At a comma the voice is quiet** for 0.2 to 0.55 s, mostly about 0.4 s. A cut there leaves 0.4 s.
- **Joins** (51 of them, four voices at 1×, 1.5× and 2×, slow, 2026-12-29): with its sentences
  in pieces a text is 0.99 to 1.02 times as long as whole; no step between two samples within
  20 ms of a join is over 0.003, where one in a hundred in speech is over 0.12; none is quiet for
  more than 0.40 s; every word's time follows the one before; no piece was late in the middle of
  a sentence. Nobody has listened to them.
- **What Standard in full detail costs beside Standard** ("Better" from here on; 2026-12-30, medians of three rounds, by threads). The app reckons
  with 1.3, and takes an estimate to be a quarter off either way, 1.04 to 1.63:

  | Processor | 4 | 2 | 1 |
  | --- | --- | --- | --- |
  | as it is | 1.22 | 1.28 | 1.38 |
  | without AVX-512 and VNNI, as many laptops | 1.21 | 1.25 | 1.29 |
  | without AVX2 too, as before 2013 | 0.77 | 0.78 | 0.76 |

  The last two are this processor with those instructions hidden from ONNX Runtime. On such an old one
  Better is the faster of the two, and the app promises too little until it has measured. "Slow" it is
  1.44: 0.61 and 0.88 of the time, so Better only just keeps up there. Apple's processors were not measured.
- **At twice the speed Better costs the same** for each second that is heard, as Standard does: 0.20 at 1×,
  0.21 at 1.5× and at 2× (2026-12-30, with other work going on).
- **From Play to the first sound, Better** (2026-12-30): 0.7 to 1.4 s for sentences of 11 to 117 words; slow,
  2.4 to 4.7 s, where Standard takes 1.8 to 3.9 s.
- **What Better changes** (24 sentences, Heart and Lewis, 2026-12-30): the pace and the pauses are the same
  (words as long, and within 30 ms in 19 of 20). The melody differs by 0.4 semitones at the median, Standard
  being a third of one lower on average, and the spectrum by 2.3 dB. The way a text is read, its pace and
  its stresses, is Kokoro's in both. Nobody has compared them by ear.
- **Kokoro 16-bit is not to be used** (163 MB; 2026-12-30). It is as fast as 32-bit with the same memory, and
  nearer to it than 8-bit is (1.0 to 1.3 dB, no difference in melody), but **3 of 24 sentences were
  silent from beginning to end**, most likely where a number is too large for 16 bits. The files that mix 8
  or 4 bits with 16 were not tried for that reason.
- **Kokoro "uint8"** (177 MB; 2026-12-30): as fast as 8-bit (0.153 to 0.175) and no nearer to 32-bit (2.7 dB).
  Not offered. `q4` is 305 MB, hardly smaller than 32-bit.
- **Memory of the app** (Linux, 2026-12-30): about 0.5 GB with Standard, 0.7 to 0.8 GB with Better, and at most
  1.4 GB for the second or two of changing over. Opening Better takes 0.8 s here, 1.5 s slow.
- **sherpa-onnx 2.0.4** left out a word it had no pronunciation for ("arrived") and only
  wrote a log line.
- **Word times.** Without correction the words came 40 to 60 ms after the voice (measured
  against the quiet stretches of the audio). With Kokoro's own correction of three frames
  (75 ms) and its own rounding of every sound to whole frames, they are 0.04 s early at
  normal speed and within 0.02 s either way at 1.5× and faster (medians); the worst on a
  page is 0.07 s at any speed (2026-12-29).
- **Speed.** Kokoro takes the speed as an input and shortens every sound by it, but none to
  less than 25 ms. The page takes 86.5 s at 0.8×, 69.8 s at 1×, 61.1 s at 1.2×, 45.5 s at
  1.5×, 41.9 s at 1.75× and 38.0 s at 2×, which is 1.84 times faster and not 2; every word's
  time lies inside the audio at each of them (2026-12-29).
- **Silence.** Kokoro puts about 0.3 s of silence before a sentence and 0.5 s after, which is cut
  to 0.1 s and 0.3 s. Two sentences were 0.4 s apart then, as long as the voice is quiet at a comma, and
  a page ran together. The owner heard one page with three sets of gaps and chose 0.45 s in a paragraph,
  0.9 before a new one, 1.1 after a heading and 1.6 before one (2026-12-30). The app's own sound for that
  page is the chosen recording sample for sample on a phone, and has the same gaps within 0.02 s out of the
  speakers and in the saved MP3. At 2× they are half as long. The page takes 5% longer than before (45.9 s
  and not 43.7), and the built-in story 2.5% by the guess at its length.
- **Loudness** (ITU-R BS.1770, the page, 2026-12-29). By themselves the voices lie between
  -24.3 LUFS (Michael) and -17.9 (Isabella), with peaks up to 1.6 times full scale; with
  their gains all twelve are at -21.0 to -21.1, and within 0.9 dB on another text, and no
  peak is over 0.95. In Better they come out at -20.6 to -20.9 with the same gains (2026-12-30). `readaloud speak` prints both figures. A line of four seconds comes out
  up to 2.9 dB apart, so the samples are each brought to -21.0.
- **A character of prose takes about 57 ms to say**, which is what the time left is
  guessed from before a sentence has been spoken.

## Storyteller

Phonon 31M as the app runs it: the weights worked with as 32-bit numbers, faster and slower made of the finished
sound, each word's time found in it ([word-times.md](word-times.md)). 2026-12-30, the same page and the same four
threads, medians of three; "slow" is one thread and 64% of a core.

| The work, as a part of the time that is heard | Full | Half | A third | Slow |
| --- | --- | --- | --- | --- |
| Storyteller | 0.067 to 0.075 | 0.142 | 0.218 | 0.24 |
| Storyteller at 2× | 0.146 to 0.167 | | | 0.48 |
| Standard, on the same day | 0.15 to 0.16 | 0.29 to 0.40 | 0.46 | 0.60 |
| Standard at 2× | 0.15 to 0.16 | | | 0.62 |

- **At 2× it is twice the work**, since it speaks at its own pace and the sound is pushed together. It keeps up
  all the same, also on the slow one, and asks less there than Standard. The app reckons with 0.45 of Standard's work at
  normal speed.
- **From Play to the first sound**, for sentences of 11, 35, 64 and 117 words: 0.2, 0.6, 1.1 and 1.4 s; slow,
  0.7, 1.3, 1.4 and 1.4 s, at 2× too. The rest of each was there before it was wanted, by three seconds at 1×
  and by 0.8 s at 2×.
- **Four sentences of 32 to 117 words** in two voices were understood to the last word by a recogniser.
- **32 bits and not 8.** The runtime has fast code for 8-bit numbers only if the app is compiled for processors
  with AVX. Compiled for all of them, as an installer has to be, 8 bits were the slow ones.
- **The gaps between sentences** are those of the other sets (`the_voices_of_every_set` in `src-tauri/src/gaps.rs`
  finds them in the sound): within 20 ms, but for a word that ends in a breath, where it is up to 0.1 s more.
- **Loudness.** By themselves the twelve voices are 0.5 dB too loud (Hugh) to 2.5 dB too quiet (Miles) for -21
  LUFS. With their gains the page comes out at -20.9 to -21.1 in all of them, with no peak over 0.95.
- **Memory of the app** (Linux): 0.3 GB after a start with it and 0.4 GB while it reads, where Standard has 0.5
  to 0.6; 1.1 GB for the second in which both are there. It takes 0.3 s to open, 0.7 s slow. After nine changes to and fro 0.1 GB was
  not given back, in pieces too small for it, and it did not grow from there.
- **Without the runtime's second copy of the weights** (up to 0.25 GB, for each thread that has spoken, and never
  given back) it takes 6% longer. That is what the app does.

The scripts are in `scripts/bench/`. They need Python packages that the app does not
(`onnxruntime`, `sherpa-onnx`, `kokoro-onnx`, `ptts`).
