import { expect, test } from "vitest";

import { toProblem } from "./problem";

test("a problem is taken as it is", () => {
  const problem = { kind: "no-speakers", detail: "no device" };
  expect(toProblem(problem)).toBe(problem);
});

test("anything else is another problem, with what it said", () => {
  expect(toProblem(new Error("it broke"))).toEqual({ kind: "other", detail: "it broke" });
  expect(toProblem("it broke")).toEqual({ kind: "other", detail: "it broke" });
  expect(toProblem({ kind: "unheard-of", detail: "x" })).toEqual({
    kind: "other",
    detail: '{"kind":"unheard-of","detail":"x"}',
  });
  expect(toProblem(undefined)).toEqual({ kind: "other", detail: "undefined" });
});
