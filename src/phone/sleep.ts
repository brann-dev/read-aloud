/**
 * The sleep timer of a phone. It does what the one in `crates/player/src/sleep.rs` does, and
 * counts what is heard, so it stands still through a pause and a wait.
 */
import type { SleepChoice, SleepTimer } from "../backend/types";

const MINUTE_MS = 60_000;
/** How much quieter the voice gets over the last minute, evenly to the ear. */
const FADE_DB = 30;

export type Countdown = {
  /** A sentence of this length was heard to its end. */
  sentenceEnded: (durationMs: number) => void;
  /** So much of a sentence was heard, and it was left there. */
  sentenceLeft: (positionMs: number) => void;
  /** Whether the reading is to pause where a sentence ended, which may have ended a chapter. */
  isDue: (chapterEnded: boolean) => boolean;
  /** Whether anything is left for it to do once the document has been heard to its end. */
  outlastsTheText: () => boolean;
  timer: (positionMs: number) => SleepTimer;
  /** How loud the voice is to be, 1 for as it is. */
  volume: (positionMs: number) => number;
};

/** Set when `positionMs` of the sentence that is being heard had been said. */
export function countdown(choice: Exclude<SleepChoice, "off">, positionMs: number): Countdown {
  const minutes = typeof choice === "number" ? choice : null;
  /** How much was left when the sentence began that is being heard. */
  let leftMs = (minutes ?? 0) * MINUTE_MS + positionMs;
  const left = (position: number): number => Math.max(0, leftMs - position);

  return {
    sentenceEnded: (durationMs) => {
      leftMs = left(durationMs);
    },
    // Something always stays: whoever goes elsewhere in the last sentence is awake, and hears
    // one there.
    sentenceLeft: (position) => {
      leftMs = Math.max(1, left(position));
    },
    isDue: (chapterEnded) => (minutes === null ? chapterEnded : leftMs === 0),
    outlastsTheText: () => minutes !== null && leftMs > 0,
    timer: (position) => ({
      choice,
      minutesLeft: minutes === null ? null : Math.max(1, Math.ceil(left(position) / MINUTE_MS)),
    }),
    volume: (position) => {
      if (minutes === null || left(position) >= MINUTE_MS) return 1;
      return 10 ** ((-FADE_DB * (1 - left(position) / MINUTE_MS)) / 20);
    },
  };
}
