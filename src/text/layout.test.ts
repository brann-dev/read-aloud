import { expect, test } from "vitest";

import { beginsWithTitle, layoutOf } from "./layout";

const sentence = (text: string, paragraph: number) => ({ text, paragraph, estimatedMs: 1 });

test("sentences are grouped into their paragraphs, and keep their place in the document", () => {
  const sentences = [sentence("One.", 0), sentence("Two.", 0), sentence("Three.", 1)];
  expect(layoutOf({ title: "A title of its own", sentences })).toEqual({
    heading: [],
    paragraphs: [
      [
        { index: 0, text: "One." },
        { index: 1, text: "Two." },
      ],
      [{ index: 2, text: "Three." }],
    ],
  });
});

test("a title that is the first thing spoken is shown once", () => {
  const sentences = [sentence("The Notebook", 0), sentence("It began.", 1)];
  expect(layoutOf({ title: "The Notebook", sentences })).toEqual({
    heading: [{ index: 0, text: "The Notebook" }],
    paragraphs: [[{ index: 1, text: "It began." }]],
  });
});

test("also when the sentence has a full stop and the title does not", () => {
  const sentences = [sentence("Chapter one.", 0), sentence("It began.", 1)];
  expect(layoutOf({ title: "Chapter one", sentences }).heading).toEqual([
    { index: 0, text: "Chapter one." },
  ]);
});

test("a text of one line is all text", () => {
  const sentences = [sentence("Only this.", 0)];
  expect(layoutOf({ title: "Only this.", sentences })).toEqual({
    heading: [],
    paragraphs: [[{ index: 0, text: "Only this." }]],
  });
});

test("a first paragraph that only begins with the title stays whole", () => {
  const sentences = [sentence("Hello.", 0), sentence("How are you?", 0)];
  expect(layoutOf({ title: "Hello.", sentences }).heading).toEqual([]);
});

test("a title that is only how the text begins would be read twice", () => {
  const sentences = [sentence("Hello.", 0), sentence("How are you?", 0), sentence("Fine.", 1)];
  for (const title of ["Hello", "Hello. How are you?", "Hello. How are…"]) {
    expect(beginsWithTitle({ title, sentences })).toBe(true);
  }
  expect(beginsWithTitle({ title: "A letter", sentences })).toBe(false);
  expect(beginsWithTitle({ title: "", sentences })).toBe(false);
});

test("a line the document calls a heading is its title in capitals too, and of two sentences", () => {
  const sentences = [sentence("CHAPTER 4.", 0), sentence("THE STAIRS", 0), sentence("It began.", 1)];
  const title = "Chapter 4. The Stairs";
  expect(layoutOf({ title, sentences, headings: [0] }).heading).toHaveLength(2);
  expect(layoutOf({ title, sentences, headings: [] }).heading).toEqual([]);
  // Another heading than the title stays where it is.
  expect(layoutOf({ title: "The Stairs", sentences, headings: [0] }).paragraphs).toHaveLength(2);
});

test("a title that only begins the first word is not repeated by it", () => {
  expect(beginsWithTitle({ title: "The", sentences: [sentence("There it was.", 0)] })).toBe(false);
});
