/** For the tests: an audio element that sounds nothing, and a computer that answers when told. */
import { vi } from "vitest";

import type { Document, Place, Word } from "../backend/types";
import type { HeardElsewhere } from "./news";
import type { Piece, Times } from "./pieces";
import { createPlayer } from "./player";
import type { AudioElement, Player } from "./player";

/** Goes the way a browser's element does, moved on by hand. */
export class FakeAudio implements AudioElement {
  currentTime = 0;
  volume = 1;
  ended = false;
  paused = true;
  /** Everything it was given to play. */
  given: string[] = [];
  /** The next `play()` is refused, as on a phone that wants a tap. */
  refuses = false;
  loads = 0;
  readonly #listeners = new Map<string, Set<() => void>>();

  get src(): string {
    return this.given.at(-1) ?? "";
  }

  set src(src: string) {
    this.given.push(src);
    this.currentTime = 0;
    this.ended = false;
    this.paused = true;
  }

  load = (): void => {
    this.loads += 1;
  };

  play = vi.fn(async (): Promise<void> => {
    if (this.refuses) {
      this.refuses = false;
      throw new DOMException("not now", "NotAllowedError");
    }
    this.paused = false;
  });

  pause = (): void => {
    if (this.paused) return;
    this.paused = true;
    queueMicrotask(() => this.tell("pause"));
  };

  addEventListener = (name: string, listener: unknown): void => {
    const listeners = this.#listeners.get(name) ?? new Set();
    listeners.add(listener as () => void);
    this.#listeners.set(name, listeners);
  };

  tell(name: string): void {
    for (const listener of this.#listeners.get(name) ?? []) listener();
  }

  /** The sound has come, and begins or goes on. */
  sounds(): void {
    this.tell("playing");
  }

  /** So much of the file has been heard. */
  at(ms: number): void {
    this.currentTime = ms / 1000;
    this.tell("timeupdate");
  }

  /** The end of the file: first it pauses, as browsers do. */
  end(): void {
    this.ended = true;
    this.paused = true;
    this.tell("pause");
    this.tell("ended");
  }
}

const word = (startMs: number, endMs: number): Word => ({ start: 0, end: 3, startMs, endMs });

/** A piece of sentences of a second each, every one a paragraph. */
export function piece(id: string, chapter: number, first: number, count: number): Piece {
  const sentences = Array.from({ length: count }, (_, at) => first + at);
  return { id, chapter, first, count, paragraphs: sentences, estimatedMs: 1000 * count };
}

export function timesOf(count: number, lengths: readonly number[] = Array(count).fill(1000)): Times {
  let startMs = 0;
  const sentences = lengths.map((durationMs) => {
    const said = { startMs, durationMs, words: durationMs === 0 ? [] : [word(100, durationMs)] };
    startMs += durationMs;
    return said;
  });
  return { durationMs: startMs, sentences };
}

/** Two chapters: "a" with three sentences and "b" with two, then "c" with two. */
export const PIECES = [piece("a", 0, 0, 3), piece("b", 0, 3, 2), piece("c", 1, 0, 2)];

export function document(id: number, place: Place = { chapter: 0, sentence: 0 }): Document {
  return {
    id,
    title: `Document ${id}`,
    chapters: [
      { title: null, estimatedMs: 5000 },
      { title: null, estimatedMs: 2000 },
    ],
    chapter: place.chapter,
    sentences: [],
    headings: [],
    sentence: place.sentence,
  };
}

/** Lets everything that has been answered be heard of. */
export async function settle(): Promise<void> {
  for (let turn = 0; turn < 12; turn += 1) await Promise.resolve();
}

export function stage() {
  const sound = new FakeAudio();
  /** Pieces that the computer is still making. Everything else it has. */
  const waiting = new Map<string, (times: Times) => void>();
  const held = new Set<string>();
  const place = { current: { chapter: 0, sentence: 0 } };
  const computer = {
    open: vi.fn(async (id: number) => document(id, place.current)),
    pieces: vi.fn(async (_id: number): Promise<Piece[]> => PIECES),
    times: vi.fn((id: string): Promise<Times> => {
      const count = PIECES.find((one) => id.startsWith(one.id))?.count ?? 1;
      if (!held.has(id)) return Promise.resolve(timesOf(count));
      return new Promise((resolve) => waiting.set(id, resolve));
    }),
    heard: vi.fn(async (_heard: HeardElsewhere) => undefined),
  };
  const player: Player = createPlayer(sound, computer);
  return {
    sound,
    computer,
    player,
    place,
    hold: (id: string) => held.add(id),
    /** The computer has made the piece that is waited for. */
    make: async (id: string): Promise<void> => {
      held.delete(id);
      waiting.get(id)?.(timesOf(PIECES.find((one) => one.id === id)?.count ?? 1));
      await settle();
    },
    /** Opens document 1 and plays until its first sentence is heard. */
    listen: async (): Promise<void> => {
      await player.open(1);
      await settle();
      player.play();
      await settle();
      sound.sounds();
    },
  };
}
