# Speech engines: what was measured

On a Ryzen 7 7800X3D held to 4 threads (`taskset -c 0-3`), a 12-sentence page of prose
(`scripts/page.txt`, about 75 s of speech), 2026-12-29. **Real-time factor** is work
divided by audio: 0.25 means four seconds of speech for one of work. "Half" and "a third"
are the same four threads held to 200% and 130% of a core, to stand in for a slower laptop.

| Engine | File | Full | Half | A third | First sentence (6.8 s long) | Memory |
| --- | --- | --- | --- | --- | --- | --- |
| **Kokoro 82M v1.0, 8-bit (in use)** | 92 MB | 0.136 | 0.275 | 0.429 | 0.9 s / 1.8 s / 2.9 s | 587 MB |
| Kokoro 82M v1.0, 32-bit | 326 MB | 0.163 | 0.327 | 0.523 | 1.1 s / 2.1 s / 3.5 s | 800 MB |
| Kokoro-Turbo (another vocoder), 32-bit | 393 MB | 0.043 | 0.086 | 0.136 | 0.3 s / 0.6 s / 0.9 s | 639 MB |
| Phonon 31M, 8-bit (pure Rust, streams) | 65 MB | 0.065 | 0.126 | 0.192 | first sound after 0.05 s | 364 MB |
| Supertonic 3 through sherpa-onnx | 122 MB | 0.107 | | | 0.8 s | 398 MB |
| Pocket TTS through sherpa-onnx, 8-bit | 93 MB | 0.285 | | | 1.4 s | 637 MB |
| Kokoro through sherpa-onnx, 32-bit / 8-bit | | 0.217 / 0.666 | | | | 722 / 555 MB |

- **On GitHub's build machines** (the app's engine, the same page, 2026-12-29): Linux and
  Windows, each one core of a Xeon Platinum 8573C running two threads, **0.62 and 0.65**,
  first sentence after 3.8 s and 4.0 s; macOS on an Apple M2 Pro (virtual, 5 processors), 0.18, first sentence after 1.2 s. One such core is
  well below the four-core laptop this is meant for, and is the slowest this has run on:
  it speaks faster than it is heard, keeps up with 1.5× and not with 2×.
- **The app's own engine matches Python on the same file**: 0.137 from Rust, 0.137 from
  `onnxruntime` in Python.
- **Threads.** 4 threads on 4 cores 0.137; 2 threads 0.218; 4 threads on 2 cores that run
  two threads each 0.222 (as fast as 2); 4 threads on 2 single-thread cores 0.364; 8 on 8
  cores 0.104. Hence the rule: as many as the computer runs at once, four at most.
- **Speed of listening.** The real-time factor must stay under 1 divided by the listening
  speed. At "a third" (0.43) Kokoro keeps up with 2× only from what it prepared ahead.
- **Kokoro 16-bit** was no faster (0.169) and its output was four times louder than the
  others: not used.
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
- **Silence.** Kokoro puts about 0.3 s of silence before a sentence and 0.5 s after. Cut
  to 0.1 s and 0.3 s, two sentences are 0.4 s apart; a new paragraph adds 0.35 s.
- **Loudness** (ITU-R BS.1770, the page, 2026-12-29). By themselves the voices lie between
  -24.3 LUFS (Michael) and -17.9 (Isabella), with peaks up to 1.6 times full scale; with
  their gains all twelve are at -21.0 to -21.1, and within 0.9 dB on another text, and no
  peak is over 0.95. `readaloud speak` prints both figures. A line of four seconds comes out
  up to 2.9 dB apart, so the samples are each brought to -21.0.
- **A character of prose takes about 57 ms to say**, which is what the time left is
  guessed from before a sentence has been spoken.

The scripts are in `scripts/bench/`. They need Python packages that the app does not
(`onnxruntime`, `sherpa-onnx`, `kokoro-onnx`, `ptts`).
