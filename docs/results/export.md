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

Nobody has listened to a file yet, or tried one on a phone, a music player, Windows or a Mac.
