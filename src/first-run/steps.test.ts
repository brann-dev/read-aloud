import { expect, test } from "vitest";

import { isFirstRun, stepAfter } from "./steps";

test("the welcome, then the voice, then something to hear", () => {
  expect(stepAfter("/welcome")).toBe("/voice");
  expect(stepAfter("/voice")).toBe("/library");
  expect(["/welcome", "/voice", "/library", "/read/1"].map(isFirstRun)).toEqual([true, true, false, false]);
});
