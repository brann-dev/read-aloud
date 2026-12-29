import { expect, test } from "vitest";

import { fetchedShare, stillFetching } from "./fetched";

test("the share that is here, also of a download without a size", () => {
  expect(fetchedShare({ doneBytes: 25, totalBytes: 100 })).toBe(0.25);
  expect(fetchedShare({ doneBytes: 0, totalBytes: 0 })).toBe(0);
  expect(fetchedShare({ doneBytes: 101, totalBytes: 100 })).toBe(1);
});

test("opening voices that are here already is not a download", () => {
  expect(stillFetching({ state: "downloading", doneBytes: 25, totalBytes: 100 })).toBe(true);
  expect(stillFetching({ state: "downloading", doneBytes: 100, totalBytes: 100 })).toBe(false);
  expect(stillFetching({ state: "ready" })).toBe(false);
});
