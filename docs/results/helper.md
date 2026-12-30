# The voices that ask for a graphics card: what was measured

Ming 3.0 TTS 0.5B and Qwen3-TTS 0.6B and 1.7B, all with 8 bits, through the helper
([architecture.md](../architecture.md#the-voices-that-ask-for-a-graphics-card)), 2026-12-30. **From one computer**:
an NVIDIA RTX 3090 through Vulkan, on Linux, which did other work beside it. The text is a page of 538 words.

| | Ming, a voice of its own | Qwen 0.6B, from a recording | Qwen 1.7B, from a recording |
| --- | --- | --- | --- |
| Work for a second of speech | 0.39 to 0.45 s | 0.19 to 0.23 s | 0.22 to 0.24 s |
| First sound after the text was given | 0.13 s | 0.07 s | 0.08 s |
| Ready after the start of the helper | 3 to 4 s | 4 to 13 s | 8 to 9 s |
| The card's memory, at most | 2,082 MiB | 3,470 MiB | 4,336 MiB |
| The computer's own memory | 0.8 GB | 2.1 GB | 2.1 GB |
| Words that a speech recogniser heard otherwise, of 478 ("the" and "of" left out) | 2 | 2 | 2 |

- **It does not grow.** The most is reached within half a minute, and it stayed there over twelve minutes of
  speech with Ming, ten with Qwen 0.6B and five with 1.7B. Some runs with Ming kept to 1,388 MiB; why is not known.
- **The very first start** has the driver translate the programs for its card: 18 s with Ming, once. The driver
  keeps them (5 MB, in a folder of the app's on Linux), and later it is 1.4 s.
- **Stopping** in the middle of a sentence is heeded at once, and the next text is heard after 0.2 to 0.3 s.
- **The helper killed** in the middle of a sentence is an error, and the next reading starts it again: first
  sound after 2.8 s.
- **Without a card it is of no use**: Ming on the processor (8 cores, with other work beside it) took 2.9 to
  3.4 s for a second of speech.
- **A piece asked for again** came out the same to the sample with Ming, in another `take` in another way
  (4.6, 4.7 and 4.6 s for the same words). Qwen's comes out another way each time, also in the same take, when
  the helper has said other things before.

## As the app reads with them

2026-12-30, on the same card, through the app's own path: a sentence is asked for at a time, and cut out of what was
said in one go ([architecture.md](../architecture.md#several-sentences-in-one-go)). The text is 63 paragraphs of three
novels, 5,172 words, and a harder one of 2,709 words with long sentences and French names.

| | Audiobook (Ming) | Characters (Qwen 1.7B) |
| --- | --- | --- |
| First sound for somebody who presses Play, the middle one and the slowest of 24 | 0.79 and 0.92 s | 0.83 and 0.97 s |
| Work for a second of speech | 0.38 s | 0.20 to 0.26 s |
| Ready after it was chosen, the first time on a computer and later | 11 s, 1.9 s | 16 s, 3.5 s |
| Of the cuts between two sentences, inside the pause | 23 of 24, and the other 15 ms from it | 56 of 58, the others at most 30 and 85 ms from it |
| The pause itself, the middle one | 0.41 s | 0.59 s |

The cuts were held against another aligner's words (Qwen3's, which goes in steps of 80 ms) and against what is quiet in
the sound. No word was cut in two. Most sentences of Audiobook need no cut: 139 sentences were said in 115 runs, those
of Characters 91 in 33.

**The card's memory** was back within two seconds after another set was chosen, and at once when the app was closed. After
ten minutes without reading it was back too. A phone that asks when the program has to be started first gets its first
22 seconds of sound after 8 seconds. With the program ended by hand in the middle of a book, the reading went on; ended three times in a row,
Standard read on at the same sentence.

### Words that are left out

Ming skips a phrase now and then, mostly in long sentences; Qwen lost 1 word of 5,172. Two words in a row that would have
less than 22 ms for each of their sounds count as left out. By what a recogniser heard, that finds 30 of 33 sentences
in which something was missing, and is wrong about 1 of 482.

Said again up to twice where that is found, the harder text lost 31 words of 2,709 in place of 54, and 8 sentences of
139 lacked something in place of 13. Of those 8, four still lacked it after the third time; in the others it
was a single word, or the check did not see it.

### The voices of Characters

Nine candidates read the same 419 words, and a recogniser listened. "Pace" is words a minute, and how far the
paragraphs are from each other in it.

| Voice | Words heard otherwise | Pace |
| --- | --- | --- |
| Arthur | 5 | 218 ± 9 |
| Laurel | 3 | 225 ± 11 |
| Tom | 4 | 233 ± 13 |
| Nora | 5 | 221 ± 13 |
| Beatrice | 4 | 202 ± 8 |
| Angus | 2 | 217 ± 12 |
| Maeve | 6 | 228 ± 6 |
| Alfie | 11 | 219 ± 14 |
| Bram | 4 | 199 ± 16 |

Alfie got stuck once ("tell tell tell me"). In a longer text, 2,422 words, nothing like it came again: 26 words were heard
otherwise, most of them spelled in another way only, and the pace of the sentences is as even as Arthur's (201 ± 32
words a minute and 200 ± 35). All nine are offered. Ming's four voices: 2 to 6 words of the 419.

### When each word is said

There is no truth to hold the marked word against, only the other aligner. Kokoro tells its own times, and was held
against it on the same sentences: the two new sets are as near to it as Kokoro is, but for one word in a hundred.

| How far the start of a word is from the aligner's | Half of them within | 95 in a hundred | 99 in a hundred |
| --- | --- | --- | --- |
| Kokoro, which knows (2,017 words) | 30 ms | 70 ms | 100 ms |
| Characters, the same words | 24 ms | 80 ms | 204 ms |
| Audiobook, the harder text (1,699 words) | 26 ms | 92 ms | 574 ms |

Of the 42 words of Audiobook that are more than 0.2 s off, 41 stand in sentences in which Ming left something out.

## How long Ming's pieces are

A text of 274 words, spoken three times in each way and heard by a speech recogniser:

| Pieces of | Words lost, of 822 |
| --- | --- |
| up to 130 letters | 7 |
| 300 to 500 letters | 23 |

The shorter ones have more joins, and at a join the sound of the room behind the voice may change. The owner
heard that and prefers it to the voice prompts that were cleaned against it. Qwen was given paragraphs: given
a whole page at once it speaks faster and faster.

## On the three systems

Built and tried by the Helper workflow on GitHub's machines, 2026-12-30. They have no card that could speak, so
the processor spoke one sentence of 11 words with each engine. A speech recogniser heard every word of it, on all
three.

| | Windows x64 | macOS, Apple silicon | Linux x64 |
| --- | --- | --- | --- |
| The library | 72.4 MB in 13 files | 8.1 MB in one | 84.5 MB in 18 files |
| The helper | 0.6 MB | 0.6 MB | 0.6 MB |
| Both, packed | 7 MB as the installer packs | 3 MB | 28 MB more in the `.deb` (41.8 to 70.1 MiB) |
| Building the library | 9 to 14 minutes | 3.5 minutes | 8 minutes |
| Fetching it from the cache instead | 2 s | 1 s | 1 s |
| Work for a second of speech, Ming and Qwen 0.6B, processor | 7.1 and 7.5 s | 3.1 and 6.3 s | 5.5 and 9.7 s |
| Asks of the system | Microsoft's runtime (three of the four files that the app brings), `vulkan-1.dll` for the card's part only | macOS 13.3 | glibc 2.34, libstdc++ of GCC 12, `libvulkan.so.1` for the card's part only |

- **Without Vulkan** on a computer (GitHub's have none) the helper starts all the same and says that there is no card.
- **A real Mac's card is untried.** GitHub's Macs are virtual, and their card lacks what every one since the M1
  has: both engines end there with `unsupported op`, for operations that audio.cpp's table grants to real ones.
  All the operations that either engine asked of the card on Linux are in that table.
- **A Mac looks at its card for 15 to 20 s the first time**, and in a tenth of a second from then on.

