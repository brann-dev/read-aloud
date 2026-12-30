# When each word is said: what was measured

For an engine that does not tell (Phonon). 2026-12-30. Kokoro does tell, so its own times are the truth: 300
sentences that it spoke, from three novels and an encyclopaedia, at 1× and 1.5×, in four voices
(`af_bella`, `bm_george`, `am_puck`, `bf_isabella`). Neither the voices nor the texts had to do with how
the network was taught. How far the start of a word is off, over 5,218 words (wav2vec2: 4,444, without
the sentences that have figures in them):

| From | Half of them within | 95 in a hundred | 99 in a hundred | The worst | It takes |
| --- | --- | --- | --- | --- | --- |
| The text alone: letters, over the sentence's length | 131 ms | 552 ms | 880 ms | 1.9 s | nothing |
| The text and the pauses in the sound: how long Kokoro's sounds are, fitted between the pauses | 65 ms | 308 ms | 563 ms | 1.2 s | nothing |
| `wav2vec2-base-960h`, 8-bit, less the 48 ms that it is late | 11 ms | 45 ms | 90 ms | 0.62 s | 95 MB more to download, 0.4 GB more memory, 0.09 of the time that is heard |
| **A small network of our own (in use)** | **12 ms** | **44 ms** | **71 ms** | **0.28 s** | 149 KB in the program, 0.0014 of the time |

- **What decided:** the text and the pauses are a third of a second off for one word in twenty, which is
  another word on the screen. The two that listen are as good as each other, and as exact as Kokoro's
  own times, which come in steps of 25 ms.
- **Of a sentence that is still being made** the words that are told are as exact: 13 ms and 48 ms.
- **On Phonon's speech there is no truth.** The two ways that listen were held against each other there: 288
  sentences in 32 voices, 3,916 words. Half are within 16 ms of each other and 95 in a hundred within
  56 ms; on Kokoro's speech, where both are right, that is 15 and 54 ms. So it hears a voice that it was
  not taught with as well as those that it was.
- **No other small network was taken.** Charsiu's (23 MB with 8 bits) says nowhere under which licence its
  weights are; the common aligner of 1,130 languages is for non-commercial use only.

`cargo run --release -p readaloud-word-times --example measure -- FOLDER` measures it again. The folder is
made by the example `timed_sounds` of `readaloud-core`; how the network was taught is in
`crates/word-times/data/NOTICE.md`.
