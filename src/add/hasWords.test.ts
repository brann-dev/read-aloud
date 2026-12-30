import { expect, test } from "vitest";

import { hasWords } from "./hasWords";

test("letters and digits of any alphabet can be read", () => {
  for (const text of ["a", " 7 ", "Привет", "日本", "é"]) expect(hasWords(text)).toBe(true);
});

test("white space, signs and pictures cannot", () => {
  for (const text of ["", " \n\t", "?! …", "—", "🎧"]) expect(hasWords(text)).toBe(false);
});
