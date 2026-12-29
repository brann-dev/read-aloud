import { describe, expect, test } from "vitest";

import type { Sentence, Word } from "../backend/types";
import { elapsedAt, timeline, wordAt } from "./timeline";

const word = (startMs: number, endMs: number): Word => ({ start: 0, end: 1, startMs, endMs });
const sentence = (estimatedMs: number): Sentence => ({ text: "x", paragraph: 0, estimatedMs });

describe("the word being said", () => {
  const words = [word(100, 300), word(300, 500), word(900, 1200)];

  test("is none before the first", () => {
    expect(wordAt(words, 0)).toBeNull();
    expect(wordAt(words, 99)).toBeNull();
    expect(wordAt([], 50)).toBeNull();
  });

  test("changes exactly when the next one starts", () => {
    expect(wordAt(words, 100)).toBe(0);
    expect(wordAt(words, 299)).toBe(0);
    expect(wordAt(words, 300)).toBe(1);
    expect(wordAt(words, 900)).toBe(2);
  });

  test("stays the last one said in a pause, and after the end", () => {
    expect(wordAt(words, 700)).toBe(1);
    expect(wordAt(words, 5000)).toBe(2);
  });
});

describe("the whole document", () => {
  const sentences = [sentence(1000), sentence(2000), sentence(3000)];

  test("is as long as the guesses until something has been spoken", () => {
    expect(timeline(sentences, new Map())).toEqual({ starts: [0, 1000, 3000], totalMs: 6000 });
  });

  test("takes the real length of a spoken sentence, which moves the ones after it", () => {
    expect(timeline(sentences, new Map([[0, 1500]]))).toEqual({
      starts: [0, 1500, 3500],
      totalMs: 6500,
    });
  });

  test("how far along the voice is", () => {
    const line = timeline(sentences, new Map([[0, 1500]]));
    const spoken = { chapter: 0, sentence: 1, positionMs: 0, durationMs: 2000, words: [] };
    expect(elapsedAt(line, { state: "idle", chapter: 0, sentence: 0 }, 0)).toBe(0);
    expect(elapsedAt(line, { state: "idle", chapter: 0, sentence: 2 }, 0)).toBe(3500);
    expect(elapsedAt(line, { state: "playing", ...spoken }, 400)).toBe(1900);
    expect(elapsedAt(line, { state: "preparing", chapter: 0, sentence: 2 }, 0)).toBe(3500);
    expect(elapsedAt(line, { state: "finished" }, 0)).toBe(6500);
  });

  test("a place outside the document is its end, not a number that is none", () => {
    const line = timeline(sentences, new Map());
    expect(elapsedAt(line, { state: "preparing", chapter: 0, sentence: 12 }, 0)).toBe(6000);
    expect(timeline([], new Map())).toEqual({ starts: [], totalMs: 0 });
  });
});
