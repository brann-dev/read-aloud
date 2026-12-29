import type { Playback } from "./types";

/**
 * The backend's last word on the playback, with what the screens need to know about it that
 * a single message does not carry.
 */
export type Heard = {
  playback: Playback;
  /** When the message came, on the clock of `performance.now()`. */
  at: number;
  /** How long the sentences spoken so far really took, by their index. */
  durations: ReadonlyMap<number, number>;
  /** While preparing: the voice ran out of prepared sentences, as against starting or jumping. */
  behind: boolean;
};

const NONE: ReadonlyMap<number, number> = new Map();

export function hear(before: Heard | undefined, playback: Playback, at: number): Heard {
  return {
    playback,
    at,
    durations: durationsAfter(before, playback),
    behind: fellBehind(before, playback),
  };
}

function durationsAfter(before: Heard | undefined, playback: Playback): Heard["durations"] {
  // Idle is a document nobody has listened to yet: what was measured belongs to another one.
  if (before === undefined || playback.state === "idle") return NONE;
  if (playback.state !== "playing" && playback.state !== "paused") return before.durations;
  const { sentence, durationMs } = playback;
  // Paused before the sentence was ready: it has no length yet.
  if (durationMs <= 0 || before.durations.get(sentence) === durationMs) return before.durations;
  return new Map(before.durations).set(sentence, durationMs);
}

function fellBehind(before: Heard | undefined, playback: Playback): boolean {
  if (before === undefined || playback.state !== "preparing") return false;
  const last = before.playback;
  if (last.state === "preparing" && last.sentence === playback.sentence) return before.behind;
  return last.state === "playing" && last.sentence === playback.sentence - 1;
}

/** The sentence to mark: the one being spoken, or the first before anything has been. */
export function currentSentence(playback: Playback): number | null {
  switch (playback.state) {
    case "idle":
      return 0;
    case "finished":
      return null;
    default:
      return playback.sentence;
  }
}

/** How far into its sentence the voice is at `now`: by the clock since the last message. */
export function positionAt({ playback, at }: Heard, now: number): number {
  if (playback.state === "paused") return playback.positionMs;
  if (playback.state !== "playing") return 0;
  return Math.min(playback.positionMs + Math.max(0, now - at), playback.durationMs);
}
