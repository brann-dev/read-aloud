import { expect, test } from "vitest";

import { createFakeBackend, fakeOptions } from "./fake";

const libraryOf = (asked: string) => createFakeBackend(fakeOptions(`?fake=${asked}`)).library();

test("the wireframes' library has their five things, as long as they are there", async () => {
  const { entries, lastOpened } = await libraryOf("desk");
  const minutes = entries.map((entry) =>
    entry.state === "ready" ? [entry.title, Math.round(entry.estimatedMs / 60_000)] : [],
  );
  expect(minutes).toEqual([
    ["The Lighthouse Keeper’s Notebook", 6],
    ["How to Sharpen a Chef’s Knife", 11],
    ["Middlemarch", 31 * 60 + 20],
    ["Tenancy agreement 2026", 24],
    ["Notes for Saturday", 3],
  ]);
  expect(lastOpened).toBe(entries[0]?.id);
  expect(entries[2]).toMatchObject({ progress: { chapter: 3, chapters: 86 } });
});

test("more can be asked for: one being read in, two that failed, a library that was damaged", async () => {
  expect((await libraryOf("desk-reading-in")).entries[0]?.state).toBe("reading");
  const failed = (await libraryOf("desk-errors")).entries.slice(0, 2);
  expect(failed.map((entry) => entry.state === "failed" && entry.problem.kind)).toEqual([
    "pictures-only",
    "no-article",
  ]);
  expect((await libraryOf("desk-damaged")).problem?.kind).toBe("library-damaged");
});
