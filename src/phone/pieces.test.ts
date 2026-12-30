import { expect, test } from "vitest";

import { lastParagraph, nextParagraph, pieceAt, whereabouts } from "./pieces";
import type { Piece } from "./pieces";

const PIECES: Piece[] = [
  { id: "a", chapter: 0, first: 0, count: 4, paragraphs: [0, 1], estimatedMs: 4000 },
  // The end of the paragraph before it.
  { id: "b", chapter: 0, first: 4, count: 3, paragraphs: [6], estimatedMs: 3000 },
  { id: "c", chapter: 2, first: 0, count: 1, paragraphs: [0], estimatedMs: 1000 },
];
const at = (chapter: number, sentence: number) => ({ chapter, sentence });

test("a sentence is found in the piece that has it", () => {
  expect([at(0, 0), at(0, 3), at(0, 4), at(2, 0)].map((place) => pieceAt(PIECES, place))).toEqual([0, 0, 1, 2]);
  expect([at(0, 7), at(1, 0), at(3, 0)].map((place) => pieceAt(PIECES, place))).toEqual([-1, -1, -1]);
});

test("paragraphs are gone through across pieces and chapters", () => {
  expect(nextParagraph(PIECES, at(0, 0))).toEqual(at(0, 1));
  expect(nextParagraph(PIECES, at(0, 2))).toEqual(at(0, 6));
  expect(nextParagraph(PIECES, at(0, 6))).toEqual(at(2, 0));
  expect(nextParagraph(PIECES, at(2, 0))).toBeNull();
  expect(lastParagraph(PIECES, at(2, 0))).toEqual(at(0, 6));
  expect(lastParagraph(PIECES, at(0, 5))).toEqual(at(0, 1));
  expect(lastParagraph(PIECES, at(0, 1))).toEqual(at(0, 0));
  expect(lastParagraph(PIECES, at(0, 0))).toBeNull();
});

test("a place is so far into the whole", () => {
  expect(whereabouts(PIECES, at(0, 0))).toEqual({ beforeMs: 0, wholeMs: 8000 });
  expect(whereabouts(PIECES, at(0, 5))).toEqual({ beforeMs: 5000, wholeMs: 8000 });
  expect(whereabouts([], at(0, 5))).toEqual({ beforeMs: 0, wholeMs: 0 });
});
