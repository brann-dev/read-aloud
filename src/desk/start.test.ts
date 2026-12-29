import { expect, test } from "vitest";

import type { Entry, Library } from "../backend/types";
import { startingDocument } from "./start";

const entry = (id: number, state: "ready" | "reading"): Entry => {
  const common = { id, title: "", kind: "text", source: null, author: null, addedAt: 0 } as const;
  if (state === "reading") return { ...common, state };
  return { ...common, state, estimatedMs: 0, progress: { state: "not-started" } };
};
const library = (lastOpened: number | null, ...entries: Entry[]): Library => ({
  entries,
  lastOpened,
  problem: null,
});

test("the app shows what is being read, or was opened last", () => {
  const both = library(1, entry(1, "ready"), entry(2, "ready"));
  expect(startingDocument(both, null)).toBe(1);
  // Another window, such as a phone's, may be reading something already.
  expect(startingDocument(both, { id: 2, title: "", chapter: 0 })).toBe(2);
});

test("and nothing, when that is not there or was never opened", () => {
  expect(startingDocument(library(null, entry(1, "ready")), null)).toBeNull();
  expect(startingDocument(library(7, entry(1, "ready")), null)).toBeNull();
  expect(startingDocument(library(1, entry(1, "reading")), null)).toBeNull();
});
