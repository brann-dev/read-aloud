import type { Playback, Sentence, Word } from "../backend/types";

/**
 * Which word is being said at `positionMs`: its index, or null before the first one. In the
 * pause after a word the mark stays on it: a mark that blinks between words is tiring.
 */
export function wordAt(words: readonly Word[], positionMs: number): number | null {
  let low = 0;
  let high = words.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    const word = words[middle];
    if (word !== undefined && word.startMs <= positionMs) low = middle + 1;
    else high = middle;
  }
  return low === 0 ? null : low - 1;
}

/** Where every sentence starts in the whole document, and how long that is. */
export type Timeline = { starts: readonly number[]; totalMs: number };

/** Real lengths for the sentences that have been spoken, guesses for the rest. */
export function timeline(
  sentences: readonly Sentence[],
  durations: ReadonlyMap<number, number>,
): Timeline {
  let totalMs = 0;
  const starts = sentences.map((sentence, index) => {
    const start = totalMs;
    totalMs += durations.get(index) ?? sentence.estimatedMs;
    return start;
  });
  return { starts, totalMs };
}

/** How far into the whole document the voice is. */
export function elapsedAt(line: Timeline, playback: Playback, positionMs: number): number {
  if (playback.state === "idle") return 0;
  if (playback.state === "finished") return line.totalMs;
  const start = line.starts[playback.sentence] ?? line.totalMs;
  return Math.min(start + positionMs, line.totalMs);
}
