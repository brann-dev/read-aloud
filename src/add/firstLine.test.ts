import { expect, test } from "vitest";

import { firstLine } from "./firstLine";

test("a text is called by its first line, without the stop it ends in", () => {
  expect(firstLine("\n\n  The  Notebook.\nIt began.")).toBe("The Notebook");
  expect(firstLine("Really?")).toBe("Really?");
  expect(firstLine(" \n ")).toBe("");
});

test("a long one is cut between two words", () => {
  const title = firstLine("It was the best of times, it was the worst of times, it was the age of wisdom.");
  expect(title).toBe("It was the best of times, it was the worst of times, it was…");
  expect(firstLine("x".repeat(80))).toBe(`${"x".repeat(60)}…`);
});
