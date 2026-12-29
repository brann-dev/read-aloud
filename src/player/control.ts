import type { Problem, Setup } from "../backend/types";
import { words } from "../words";
import type { Heard } from "../backend/heard";

/** What the one large button is at the moment. */
export type Control =
  /** The voices are still on their way. */
  | { kind: "waiting"; doneBytes: number; totalBytes: number }
  | { kind: "retry-setup"; problem: Problem; totalBytes: number }
  | { kind: "retry-play"; problem: Problem; sentence: number }
  | { kind: "play" }
  /** Play, from the beginning: all of it has been heard. */
  | { kind: "again" }
  | { kind: "pause" }
  /** Pause, with a ring: a sentence is being made ready. */
  | { kind: "preparing"; behind: boolean };

export function controlFor(setup: Setup, { playback, behind }: Heard): Control {
  switch (setup.state) {
    case "needed":
      return { kind: "waiting", doneBytes: 0, totalBytes: setup.totalBytes };
    case "downloading":
      return { kind: "waiting", doneBytes: setup.doneBytes, totalBytes: setup.totalBytes };
    case "failed":
      return { kind: "retry-setup", problem: setup.problem, totalBytes: setup.totalBytes };
    case "ready":
      break;
  }
  switch (playback.state) {
    case "playing":
      return { kind: "pause" };
    case "preparing":
      return { kind: "preparing", behind };
    case "failed":
      return { kind: "retry-play", problem: playback.problem, sentence: playback.sentence };
    case "finished":
      return { kind: "again" };
    case "idle":
    case "paused":
      return { kind: "play" };
  }
}

/** Whether there are voices to read with. Until then nothing in the player moves. */
export function voicesReady({ kind }: Control): boolean {
  return kind !== "waiting" && kind !== "retry-setup";
}

export function waitingWords(behind: boolean): string {
  return behind ? words.player.catchingUp : words.player.gettingReady;
}

/**
 * What a screen reader is told. Changes of state only: never the text, which it would speak
 * over the voice, and never the counting megabytes.
 */
export function announcement(control: Control, state: Heard["playback"]["state"]): string {
  switch (control.kind) {
    case "waiting":
      return "";
    case "retry-setup":
      return words.problem(control.problem.kind, control.totalBytes);
    case "retry-play":
      return words.problem(control.problem.kind, null);
    case "pause":
      return words.player.announce.playing;
    case "preparing":
      return waitingWords(control.behind);
    case "again":
      return words.text.theEnd;
    case "play":
      return state === "paused" ? words.player.announce.paused : words.player.announce.ready;
  }
}
