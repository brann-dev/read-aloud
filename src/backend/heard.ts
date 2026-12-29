import type { Place, Playback } from "./types";

/**
 * The backend's last word on the playback, with what the screens need to know about it that
 * a single message does not carry.
 */
export type Heard = {
  playback: Playback;
  /** When the message came, on the clock of `performance.now()`. */
  at: number;
  /** The chapter the voice is in, or was at the end. */
  chapter: number;
  /** How long the sentences of that chapter spoken so far really took, by their index. */
  durations: ReadonlyMap<number, number>;
  /** While preparing: the voice ran out of prepared sentences, as against starting or jumping. */
  behind: boolean;
  /** The sentence the person asked for, until the backend says it is there. */
  asked: Place | null;
};

const NONE: ReadonlyMap<number, number> = new Map();

export function hear(before: Heard | undefined, playback: Playback, at: number): Heard {
  return {
    playback,
    at,
    chapter: placeOf(playback)?.chapter ?? before?.chapter ?? 0,
    durations: durationsAfter(before, playback),
    behind: fellBehind(before, playback),
    asked: stillAsked(before, playback),
  };
}

/** Notes which sentence is about to be asked for. */
export function ask(before: Heard, place: Place): Heard {
  return { ...before, asked: place };
}

function durationsAfter(before: Heard | undefined, playback: Playback): Heard["durations"] {
  // Idle is a document nobody has listened to yet: what was measured belongs to another one.
  if (before === undefined || playback.state === "idle") return NONE;
  if (playback.state === "finished") return before.durations;
  const durations = playback.chapter === before.chapter ? before.durations : NONE;
  if (playback.state !== "playing" && playback.state !== "paused") return durations;
  const { sentence, durationMs } = playback;
  // Paused before the sentence was ready: it has no length yet.
  if (durationMs <= 0 || durations.get(sentence) === durationMs) return durations;
  return new Map(durations).set(sentence, durationMs);
}

function fellBehind(before: Heard | undefined, playback: Playback): boolean {
  if (before === undefined || playback.state !== "preparing") return false;
  const last = before.playback;
  if (last.state === "preparing" && samePlace(last, playback)) return before.behind;
  // A step forward to the next sentence sends the same messages as running out of them.
  if (before.asked !== null && samePlace(before.asked, playback)) return false;
  if (last.state !== "playing") return false;
  return last.chapter === playback.chapter
    ? last.sentence === playback.sentence - 1
    : last.chapter < playback.chapter && playback.sentence === 0;
}

function stillAsked(before: Heard | undefined, playback: Playback): Place | null {
  if (before === undefined || playback.state === "idle" || playback.state === "failed") return null;
  const place = placeOf(playback);
  if (before.asked === null || place === null) return before.asked;
  return samePlace(before.asked, place) ? null : before.asked;
}

function samePlace(one: Place, other: Place): boolean {
  return one.chapter === other.chapter && one.sentence === other.sentence;
}

/** Where the voice is, or would begin. Null once all has been heard. */
function placeOf(playback: Playback): Place | null {
  return playback.state === "finished" ? null : playback;
}

/** The sentence to mark: the one being spoken, or where it would begin. None at the end. */
export function currentSentence(playback: Playback): number | null {
  return placeOf(playback)?.sentence ?? null;
}

/** How far into its sentence the voice is at `now`: by the clock since the last message. */
export function positionAt({ playback, at }: Heard, now: number): number {
  if (playback.state === "paused") return playback.positionMs;
  if (playback.state !== "playing") return 0;
  return Math.min(playback.positionMs + Math.max(0, now - at), playback.durationMs);
}
