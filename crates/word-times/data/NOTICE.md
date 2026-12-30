# Where the weights come from

`weights.bin`: 75 thousand numbers of 16 bits, made for this app and under its licence (Apache-2.0). No
file of anybody else's is in them.

They were taught on 2026-12-30 with 1,503 sentences (2.2 hours) that Kokoro-82M v1.0 (Apache-2.0) spoke in
24 of its English voices at 0.8 to 2 times the normal speed, and with the time of every sound as Kokoro
gives it. The sentences are from eight novels that are out of copyright. Four voices, `af_bella`, `bm_george`,
`am_puck` and `bf_isabella`, and the texts that the times were measured on (docs/results/word-times.md) were
kept out.

To make them again:

1. A list of sentences, a line `VOICE<tab>SPEED<tab>SENTENCE` for each.
2. `cargo run --release -p readaloud-core --example timed_sounds -- MODELS ONNXRUNTIME LIST FOLDER`
3. `python tools/teach.py FOLDER --out data/weights.bin --golden tests/golden.json`

Kokoro is opened with the twelve voices that the app offers. The other twelve were given to it as files with
these names.
