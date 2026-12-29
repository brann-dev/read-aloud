import { expect, test } from "vitest";

import { splitDuration } from "./duration";

test("splits a length into whole hours, minutes and seconds", () => {
  expect(splitDuration(3_725_900)).toEqual({ hours: 1, minutes: 2, seconds: 5 });
  expect(splitDuration(59_999)).toEqual({ hours: 0, minutes: 0, seconds: 59 });
});

test("nothing, and less than nothing, is no time", () => {
  expect(splitDuration(0)).toEqual({ hours: 0, minutes: 0, seconds: 0 });
  expect(splitDuration(-5000)).toEqual({ hours: 0, minutes: 0, seconds: 0 });
});
