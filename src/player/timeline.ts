import type { Document, Playback, Speed, Word } from "../backend/types";

/**
 * Which word is being said at `positionMs`: its index, or null before the first one. In the
 * pause after a word the mark stays on it: a mark that blinks between words is tiring.
 */
export function wordAt(words: readonly Word[], positionMs: number): number | null {
  return lastBefore(words, ({ startMs }) => startMs, positionMs);
}

/** One chapter's sentences laid out in the time of the whole document. */
export type Timeline = {
  chapter: number;
  /** Where every sentence of the chapter starts. */
  starts: readonly number[];
  /** Where the chapter ends. */
  endMs: number;
  /** Where every chapter after the first starts: the marks on the progress line. */
  marks: readonly number[];
  totalMs: number;
};

/**
 * Real lengths for the sentences of this chapter that have been spoken, and guesses for the
 * rest. The guesses are for normal speed, and the real lengths as long as they were.
 */
export function timeline(
  { chapters, chapter, sentences }: Pick<Document, "chapters" | "chapter" | "sentences">,
  durations: ReadonlyMap<number, number>,
  speed: Speed,
): Timeline {
  const marks: number[] = [];
  let starts: readonly number[] = [];
  let endMs = 0;
  let now = 0;
  chapters.forEach(({ estimatedMs }, index) => {
    if (index > 0) marks.push(now);
    if (index !== chapter) {
      now += estimatedMs / speed;
      return;
    }
    starts = sentences.map((sentence, place) => {
      const start = now;
      now += durations.get(place) ?? sentence.estimatedMs / speed;
      return start;
    });
    endMs = now;
  });
  return { chapter, starts, endMs, marks, totalMs: now };
}

/** How far into the whole document the voice is. */
export function elapsedAt(line: Timeline, playback: Playback, positionMs: number): number {
  if (playback.state === "finished") return line.totalMs;
  // The voice has moved on, and the sentences of its new chapter are not here yet.
  if (playback.chapter !== line.chapter) return chapterStart(line, playback.chapter);
  const start = line.starts[playback.sentence] ?? line.endMs;
  return Math.min(start + positionMs, line.totalMs);
}

export function chapterStart({ marks }: Timeline, chapter: number): number {
  return chapter === 0 ? 0 : (marks[chapter - 1] ?? 0);
}

export function chapterAt({ marks }: Timeline, ms: number): number {
  const mark = lastBefore(marks, itself, ms);
  return mark === null ? 0 : mark + 1;
}

/** The sentence of this chapter that is being said at `ms`; the first one before all of them. */
export function sentenceAt({ starts }: Timeline, ms: number): number {
  return lastBefore(starts, itself, ms) ?? 0;
}

const itself = (ms: number): number => ms;

/** The index of the last of `items` that does not start after `ms`. Their starts go up. */
function lastBefore<Item>(
  items: readonly Item[],
  startOf: (item: Item) => number,
  ms: number,
): number | null {
  let low = 0;
  let high = items.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    const item = items[middle];
    if (item !== undefined && startOf(item) <= ms) low = middle + 1;
    else high = middle;
  }
  return low === 0 ? null : low - 1;
}
