/**
 * What the screens ask of the part that does the work, and what it tells them.
 *
 * The desktop app answers through Tauri (`tauri.ts`); the phone will get the same answers
 * over HTTP. `fake.ts` answers from memory, for working on the screens in a browser and
 * for tests. The Rust side of every type here is in `src-tauri/src/contract.rs`: change
 * both together.
 */

export type Voice = {
  /** What `setVoice` takes, e.g. "af_heart". Never shown. */
  id: string;
  /** What a person sees, e.g. "Heart". */
  name: string;
  accent: "american" | "british";
  speaker: "woman" | "man";
};

/** Something went wrong. The screens choose the words from `kind`; `detail` is for a report. */
export type Problem = {
  kind:
    | "offline" // no connection, or the download's server cannot be reached
    | "interrupted" // the download stopped part-way; trying again carries on from there
    | "no-space" // the disk is full
    | "damaged" // a downloaded file did not pass its check, twice
    | "no-speakers" // nothing to play sound through
    | "other";
  detail: string;
};

/** Getting the voices onto this computer: once, on first run. */
export type Setup =
  | { state: "needed"; totalBytes: number }
  | { state: "downloading"; doneBytes: number; totalBytes: number }
  | { state: "failed"; problem: Problem; doneBytes: number; totalBytes: number }
  | { state: "ready" };

export type Sentence = {
  /** The sentence as written, without the white space around it. */
  text: string;
  /** Which paragraph it is in, from 0. Sentences of one paragraph follow each other. */
  paragraph: number;
  /** A guess at how long it takes to say at normal speed, until it has been spoken. */
  estimatedMs: number;
};

export type Document = {
  title: string;
  sentences: Sentence[];
};

/** One word of the sentence being spoken, and when it is said. */
export type Word = {
  /** Where the word is in the sentence's `text`, as `text.slice(start, end)` takes it. */
  start: number;
  end: number;
  /** From the start of the sentence's audio. */
  startMs: number;
  endMs: number;
};

/** A sentence that has audio: which one, how far into it, and its words. */
export type Spoken = {
  sentence: number;
  /** How far into the sentence the voice was when this was sent. */
  positionMs: number;
  durationMs: number;
  words: Word[];
};

export type Playback =
  | { state: "idle" }
  /** The sentence is being made ready: at the start, after a jump, or when listening has caught up. */
  | { state: "preparing"; sentence: number }
  | ({ state: "playing" } & Spoken)
  | ({ state: "paused" } & Spoken)
  | { state: "finished" }
  | { state: "failed"; sentence: number; problem: Problem };

export type Unsubscribe = () => void;

export interface Backend {
  setup(): Promise<Setup>;
  /** Starts or carries on the download. Progress and the result come through `onSetup`. */
  startSetup(): Promise<void>;
  onSetup(listener: (setup: Setup) => void): Unsubscribe;

  /** In the order to offer them. Empty until setup is ready. */
  voices(): Promise<Voice[]>;
  /** The id of the voice in use. */
  voice(): Promise<string>;
  /** Takes effect from the sentence being spoken: it is spoken again in the new voice. */
  setVoice(id: string): Promise<void>;

  /** Makes this text the document. Whatever was playing stops. */
  open(text: string): Promise<Document>;
  /** Plays from `sentence`, or carries on from where it was paused when none is given. */
  play(sentence?: number): Promise<void>;
  pause(): Promise<void>;
  playback(): Promise<Playback>;
  onPlayback(listener: (playback: Playback) => void): Unsubscribe;
}

/**
 * How the Tauri backend is reached. Commands take and return the types above as JSON.
 *
 * | Backend     | Command       | Arguments              |
 * | ----------- | ------------- | ---------------------- |
 * | setup       | `setup`       |                        |
 * | startSetup  | `start_setup` |                        |
 * | voices      | `voices`      |                        |
 * | voice       | `voice`       |                        |
 * | setVoice    | `set_voice`   | `{ id }`               |
 * | open        | `open`        | `{ text }`             |
 * | play        | `play`        | `{ sentence }` or `{}` |
 * | pause       | `pause`       |                        |
 * | playback    | `playback`    |                        |
 *
 * Events: `setup` carries a `Setup`, `playback` carries a `Playback`.
 */
export const TAURI_EVENTS = { setup: "setup", playback: "playback" } as const;
