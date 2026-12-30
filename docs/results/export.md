# Writing MP3 files: what was measured

`crates/export` on 125 s of the app's own speech (the built-in story, one voice), on a Ryzen 7
7800X3D, 2026-12-29.

- **Speed:** 300 times as fast as it plays, on one thread. The voice takes 45 times as long to
  speak it (0.148 of its length), so an export takes as long as the speaking.
- **Size:** 43.2 MB an hour, at 96 kbit/s.
- **What the rate buys.** The noise that the encoder adds, against the speech in the same narrow
  band of pitch (median): -12.9 dB at 64 kbit/s (28.8 MB an hour), -15.4 at 96, -17.4 at 128
  (57.6 MB).
- **LAME's quality setting:** at 96 kbit/s its default, 3, gave -15.4 dB; settings 2 and 0,
  called better, gave -13.2 and -13.0 and took 1.4 times as long.
- **Length:** FFmpeg and `symphonia` give back exactly as many samples as went in. `mpg123` reads
  the file without complaint.

## In the app

- **Play is as soon there with a saving under way as without one** (medians of 15 each, turn and turn
  about, the app's own story, 4 threads, 2026-12-29). From Play to the first sound: 0.50 s with and
  0.50 s without; from a press on another sentence: 0.45 s and 0.45 s. Held to 130% of a core, as a
  slow computer: 1.36 s and 1.34 s, and 1.35 s and 1.36 s.
- **What gives way ends within 16 ms** (median; 67 ms at the most), in the middle of a sentence of 19 s
  and with the computer busy with other things. Without that, whoever presses Play would wait for the
  end of it first: for a sentence like that up to 2.9 s here, and 8 s on the slow one.
- **Saving while somebody listens** at normal speed: 9.0 s of a book in a second in place of 9.8; on
  the slow one 2.8 s in place of 3.0.
- **A whole book** (The Prince, 38 chapters, guessed at 4 h 16 min) became 38 files, 4 h 27 min and
  193 MB. It was stopped, closed and killed on the way, and somebody listened and chose another
  voice. FFmpeg reads every file without a word and gives back as many samples as were written; the
  titles, the author, the numbers and the voice are right in all of them.

Nobody has listened to a file yet, or tried one on a phone, a music player, Windows or a Mac.
