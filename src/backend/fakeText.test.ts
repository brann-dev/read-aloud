import { expect, test } from "vitest";

import { sayWords, splitText, titleOf } from "./fakeText";
import { SPEEDS } from "./types";

test("blank lines make paragraphs, and white space inside a sentence is one space", () => {
  const text = "A title\n\nOne here.\nTwo here.\n\n\nThree.";
  expect(titleOf(text)).toBe("A title");
  expect(splitText(text).map(({ text, paragraph }) => [text, paragraph])).toEqual([
    ["A title", 0],
    ["One here.", 1],
    ["Two here.", 1],
    ["Three.", 2],
  ]);
});

test("a long first line is cut at a word for the title", () => {
  const title = titleOf("word ".repeat(40));
  expect(title.length).toBeLessThanOrEqual(61);
  expect(title).toMatch(/word…$/);
});

test.each(SPEEDS)("words point into the sentence, in the order they are said, at %s×", (speed) => {
  const sentence = "It did, of course.";
  const { words, durationMs } = sayWords(sentence, speed);
  expect(durationMs).toBeCloseTo(sayWords(sentence).durationMs / speed);
  expect(words.map(({ start, end }) => sentence.slice(start, end))).toEqual(["It", "did", "of", "course"]);
  let last = 0;
  for (const { startMs, endMs } of words) {
    expect(startMs).toBeGreaterThanOrEqual(last);
    expect(endMs).toBeGreaterThan(startMs);
    last = endMs;
  }
  expect(durationMs).toBeGreaterThan(last);
});
