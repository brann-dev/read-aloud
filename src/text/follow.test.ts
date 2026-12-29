import { expect, test } from "vitest";

import { distanceToFollow, distanceToPlace, isOutOfView, markToFollow } from "./follow";

const view = { top: 60, bottom: 660 };

test("the page stays still while the sentence is in view", () => {
  expect(distanceToFollow({ top: 60, bottom: 100 }, view, 0)).toBeNull();
  expect(distanceToFollow({ top: 600, bottom: 660 }, view, 0)).toBeNull();
});

test("a sentence that leaves the view is brought to a third from the top", () => {
  expect(distanceToFollow({ top: 640, bottom: 700 }, view, 0)).toBe(640 - 260);
  expect(distanceToFollow({ top: -300, bottom: -240 }, view, 0)).toBe(-300 - 260);
});

test("a long sentence goes higher, so that its end is in view too", () => {
  expect(distanceToPlace({ top: 700, bottom: 1200 }, view, 0)).toBe(700 - 160);
  expect(distanceToPlace({ top: 700, bottom: 1700 }, view, 0)).toBe(700 - 60);
});

test("a whole number of lines stays above it", () => {
  const distance = distanceToPlace({ top: 700, bottom: 730 }, view, 34);
  expect((700 - distance - view.top) % 34).toBe(0);
});

test("the word is followed only in a sentence taller than the view", () => {
  const word = { top: 900, bottom: 930 };
  const fits = { top: 700, bottom: 900 };
  const tall = { top: 100, bottom: 1200 };
  expect(markToFollow(fits, word, view)).toBe(fits);
  expect(markToFollow(tall, word, view)).toBe(word);
  expect(markToFollow(tall, null, view)).toBe(tall);
});

test("out of view is all of it, not a part", () => {
  expect(isOutOfView({ top: 640, bottom: 700 }, view)).toBe(false);
  expect(isOutOfView({ top: 660, bottom: 700 }, view)).toBe(true);
  expect(isOutOfView({ top: 0, bottom: 60 }, view)).toBe(true);
});
