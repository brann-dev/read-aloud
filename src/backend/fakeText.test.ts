import { expect, test } from "vitest";

import { sayWords, splitText } from "./fakeText";

test("blank lines make paragraphs, and white space inside a sentence is one space", () => {
  const { title, sentences } = splitText("A title\n\nOne here.\nTwo here.\n\n\nThree.");
  expect(title).toBe("A title");
  expect(sentences.map(({ text, paragraph }) => [text, paragraph])).toEqual([
    ["A title", 0],
    ["One here.", 1],
    ["Two here.", 1],
    ["Three.", 2],
  ]);
});

test("a long first line is cut at a word for the title", () => {
  const { title } = splitText("word ".repeat(40));
  expect(title.length).toBeLessThanOrEqual(61);
  expect(title).toMatch(/word…$/);
});

test("words point into the sentence, in the order they are said", () => {
  const sentence = "It did, of course.";
  const { words, durationMs } = sayWords(sentence);
  expect(words.map(({ start, end }) => sentence.slice(start, end))).toEqual(["It", "did", "of", "course"]);
  let last = 0;
  for (const { startMs, endMs } of words) {
    expect(startMs).toBeGreaterThanOrEqual(last);
    expect(endMs).toBeGreaterThan(startMs);
    last = endMs;
  }
  expect(durationMs).toBeGreaterThan(last);
});
