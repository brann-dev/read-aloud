import { expect, test } from "vitest";

import { stepFrom } from "./steps";

// Three paragraphs: 0 1 | 2 3 4 | 5
const sentences = [0, 0, 1, 1, 1, 2].map((paragraph) => ({ text: "x", paragraph, estimatedMs: 1 }));

test("a sentence back or forward, and nowhere at either end", () => {
  expect(stepFrom(sentences, 2, "back")).toBe(1);
  expect(stepFrom(sentences, 0, "back")).toBeNull();
  expect(stepFrom(sentences, 2, "forward")).toBe(3);
  expect(stepFrom(sentences, 5, "forward")).toBeNull();
});

test("a paragraph back goes to the start of this one first, then to the one before", () => {
  expect(stepFrom(sentences, 4, "back-paragraph")).toBe(2);
  expect(stepFrom(sentences, 2, "back-paragraph")).toBe(0);
  expect(stepFrom(sentences, 0, "back-paragraph")).toBeNull();
});

test("a paragraph forward goes to the start of the next", () => {
  expect(stepFrom(sentences, 0, "forward-paragraph")).toBe(2);
  expect(stepFrom(sentences, 3, "forward-paragraph")).toBe(5);
  expect(stepFrom(sentences, 5, "forward-paragraph")).toBeNull();
});

test("from past the end, back is the last sentence and the last paragraph", () => {
  expect(stepFrom(sentences, 6, "back")).toBe(5);
  expect(stepFrom(sentences, 6, "back-paragraph")).toBe(5);
  expect(stepFrom(sentences, 6, "forward")).toBeNull();
});

test("the first and the last, and neither in a text with no sentences", () => {
  expect(stepFrom(sentences, 3, "first")).toBe(0);
  expect(stepFrom(sentences, 3, "last")).toBe(5);
  expect(stepFrom([], 0, "first")).toBeNull();
  expect(stepFrom([], 0, "last")).toBeNull();
});
