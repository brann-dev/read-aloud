import { expect, test } from "vitest";

import { nextSize, toTextSize } from "./textSize";

test("a step larger or smaller stops at either end", () => {
  expect(nextSize("medium", 1)).toBe("large");
  expect(nextSize("largest", 1)).toBe("largest");
  expect(nextSize("small", -1)).toBe("small");
});

test("what was stored is used only if it is a size", () => {
  expect(toTextSize("large")).toBe("large");
  expect(toTextSize("huge")).toBe("medium");
  expect(toTextSize(null)).toBe("medium");
});
