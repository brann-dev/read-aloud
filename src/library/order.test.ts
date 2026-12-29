import { expect, test } from "vitest";

import type { Entry, Progress } from "../backend/types";
import { inOrder, nextToHear } from "./order";

const entry = (id: number, addedAt: number, state: Progress["state"] | "reading"): Entry => {
  const common = { id, title: `${id}`, kind: "text", source: null, author: null, addedAt } as const;
  if (state === "reading") return { ...common, state };
  const progress: Progress =
    state === "started" ? { state, leftMs: 1, chapter: 0, chapters: 1 } : { state };
  return { ...common, state: "ready", estimatedMs: 2, progress };
};

test("what was added last comes first, and what came together stays as it is", () => {
  const entries = [entry(1, 10, "started"), entry(2, 30, "started"), entry(3, 10, "started")];
  expect(inOrder(entries).map(({ id }) => id)).toEqual([2, 1, 3]);
});

test("after the end comes the next one down that can be heard, and then from the top", () => {
  const entries = [
    entry(5, 50, "not-started"),
    entry(4, 40, "finished"),
    entry(3, 30, "reading"),
    entry(2, 20, "finished"),
    entry(1, 10, "started"),
  ];
  expect(nextToHear(entries, 4)?.id).toBe(1);
  expect(nextToHear(entries, 1)?.id).toBe(5);
  expect(nextToHear([entry(1, 10, "finished")], 1)).toBeNull();
  expect(nextToHear([entry(1, 10, "started")], 1)).toBeNull();
});
