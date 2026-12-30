import { expect, test } from "vitest";

import { countdown } from "./sleep";

const MINUTE = 60_000;

test("minutes are counted down, and the last one stays until it is over", () => {
  const timer = countdown(15, 5000);
  const left = (position: number) => timer.timer(position).minutesLeft;
  expect([left(5000), left(5000 + 59_999), left(5000 + MINUTE)]).toEqual([15, 15, 14]);
  timer.sentenceEnded(5000 + 14 * MINUTE);
  expect([left(0), left(90_000), timer.isDue(true)]).toEqual([1, 1, false]);
  timer.sentenceEnded(2 * MINUTE);
  expect([timer.isDue(false), timer.outlastsTheText()]).toEqual([true, false]);
  timer.sentenceLeft(500);
  expect(timer.isDue(false), "there is one more sentence for somebody who is awake").toBe(false);
});

test("the end of a chapter is one whatever the time", () => {
  const timer = countdown("end-of-chapter", 0);
  expect(timer.timer(0)).toEqual({ choice: "end-of-chapter", minutesLeft: null });
  expect([timer.isDue(false), timer.isDue(true), timer.outlastsTheText()]).toEqual([false, true, false]);
  expect(timer.volume(500_000)).toBe(1);
});

test("the last minute gets quieter evenly to the ear, and never silent", () => {
  const timer = countdown(15, 0);
  timer.sentenceEnded(13 * MINUTE);
  const decibels = (position: number) => 20 * Math.log10(timer.volume(position));
  expect(timer.volume(MINUTE)).toBe(1);
  expect(decibels(80_000)).toBeCloseTo(-10);
  expect(decibels(120_000)).toBeCloseTo(-30);
  expect(decibels(500_000)).toBeCloseTo(-30);
});
