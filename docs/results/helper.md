# The voices that ask for a graphics card: what was measured

Ming 3.0 TTS 0.5B and Qwen3-TTS 0.6B and 1.7B, all with 8 bits, through the helper
([architecture.md](../architecture.md#the-voices-that-ask-for-a-graphics-card)), 2026-12-30. **From one computer**:
an NVIDIA RTX 3090 through Vulkan, on Linux, which did other work beside it. The text is a page of 538 words.

| | Ming, a voice of its own | Qwen 0.6B, from a recording | Qwen 1.7B, from a recording |
| --- | --- | --- | --- |
| Work for a second of speech | 0.39 to 0.45 s | 0.19 to 0.23 s | 0.22 to 0.24 s |
| First sound after the text was given | 0.13 s | 0.07 s | 0.08 s |
| Ready after the start of the helper | 3 to 4 s | 4 to 13 s | 8 to 9 s |
| The card's memory | 2,082 MiB | 3,470 MiB | 4,336 MiB |
| The computer's own memory | 0.8 GB | 2.1 GB | 2.1 GB |
| Words that a speech recogniser heard otherwise, of 478 | 2 | 2 | 2 |

- **It does not grow.** The memory is reached within half a minute and stayed there over twelve minutes of
  speech with Ming, ten with Qwen 0.6B and five with 1.7B.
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

Built and tried by the Helper workflow on GitHub's machines, which have no card that could speak.

