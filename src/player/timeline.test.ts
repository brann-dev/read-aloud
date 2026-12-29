import { describe, expect, test } from "vitest";

import type { Sentence, Word } from "../backend/types";
import { chapterAt, elapsedAt, sentenceAt, timeline, wordAt } from "./timeline";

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

const NOTHING = new Map<number, number>();

describe("a text of one chapter", () => {
  const sentences = [sentence(1000), sentence(2000), sentence(3000)];
  const text = { chapters: [{ title: null, estimatedMs: 6000 }], chapter: 0, sentences };

  test("is as long as the guesses until something has been spoken", () => {
    expect(timeline(text, NOTHING, 1)).toEqual({
      chapter: 0,
      starts: [0, 1000, 3000],
      endMs: 6000,
      marks: [],
      totalMs: 6000,
    });
  });

  test("takes the real length of a spoken sentence, which moves the ones after it", () => {
    expect(timeline(text, new Map([[0, 1500]]), 1)).toMatchObject({
      starts: [0, 1500, 3500],
      totalMs: 6500,
    });
  });

  test("how far along the voice is", () => {
    const line = timeline(text, new Map([[0, 1500]]), 1);
    const spoken = { chapter: 0, sentence: 1, positionMs: 0, durationMs: 2000, words: [] };
    expect(elapsedAt(line, { state: "idle", chapter: 0, sentence: 0 }, 0)).toBe(0);
    expect(elapsedAt(line, { state: "idle", chapter: 0, sentence: 2 }, 0)).toBe(3500);
    expect(elapsedAt(line, { state: "playing", ...spoken }, 400)).toBe(1900);
    expect(elapsedAt(line, { state: "preparing", chapter: 0, sentence: 2 }, 0)).toBe(3500);
    expect(elapsedAt(line, { state: "finished" }, 0)).toBe(6500);
  });

  test("a place outside the document is its end, not a number that is none", () => {
    const line = timeline(text, NOTHING, 1);
    expect(elapsedAt(line, { state: "preparing", chapter: 0, sentence: 12 }, 0)).toBe(6000);
    const empty = { chapters: [{ title: null, estimatedMs: 0 }], chapter: 0, sentences: [] };
    expect(timeline(empty, NOTHING, 1)).toMatchObject({ starts: [], totalMs: 0 });
  });
});

describe("a book", () => {
  // The voice is in the second of three chapters.
  const chapters = [10_000, 6000, 20_000].map((estimatedMs) => ({ title: null, estimatedMs }));
  const book = { chapters, chapter: 1, sentences: [sentence(2000), sentence(4000)] };

  test("is timed as a whole, with a mark where each chapter starts", () => {
    expect(timeline(book, NOTHING, 1)).toEqual({
      chapter: 1,
      starts: [10_000, 12_000],
      endMs: 16_000,
      marks: [10_000, 16_000],
      totalMs: 36_000,
    });
  });

  test("is shorter at a higher speed, but for what has been measured at it", () => {
    expect(timeline(book, new Map([[0, 900]]), 2)).toEqual({
      chapter: 1,
      starts: [5000, 5900],
      endMs: 7900,
      marks: [5000, 7900],
      totalMs: 17_900,
    });
  });

  test("the chapters before the voice count as heard", () => {
    const line = timeline(book, NOTHING, 1);
    expect(elapsedAt(line, { state: "preparing", chapter: 1, sentence: 1 }, 0)).toBe(12_000);
    // Gone on, and the sentences of the third chapter are not here yet.
    expect(elapsedAt(line, { state: "preparing", chapter: 2, sentence: 4 }, 0)).toBe(16_000);
  });

  test("what is at a time: which chapter, and which sentence of the one that is here", () => {
    const line = timeline(book, NOTHING, 1);
    expect([0, 9999, 10_000, 15_999, 16_000, 99_000].map((ms) => chapterAt(line, ms))).toEqual([
      0, 0, 1, 1, 2, 2,
    ]);
    expect([10_000, 11_999, 12_000, 15_000].map((ms) => sentenceAt(line, ms))).toEqual([0, 0, 1, 1]);
  });
});
