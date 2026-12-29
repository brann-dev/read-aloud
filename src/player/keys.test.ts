import { describe, expect, test } from "vitest";

import { keyAction } from "./keys";
import type { KeyPress } from "./keys";

const press = (key: string, more: Partial<KeyPress> = {}): KeyPress => ({
  key,
  shift: false,
  command: false,
  alt: false,
  repeat: false,
  ...more,
});

test("the keys of the player", () => {
  expect(keyAction(press(" "), "page")).toBe("toggle");
  expect(keyAction(press("ArrowLeft"), "page")).toBe("back");
  expect(keyAction(press("ArrowRight"), "page")).toBe("forward");
  expect(keyAction(press("ArrowLeft", { shift: true }), "page")).toBe("back-paragraph");
  expect(keyAction(press("ArrowRight", { shift: true }), "page")).toBe("forward-paragraph");
  expect(keyAction(press("ArrowUp"), "page")).toBe("faster");
  expect(keyAction(press("ArrowDown"), "page")).toBe("slower");
  expect(keyAction(press("Escape"), "page")).toBe("leave");
  expect(keyAction(press("a"), "page")).toBeNull();
});

test("Ctrl or Cmd with + and -, however + is typed", () => {
  for (const key of ["+", "="]) expect(keyAction(press(key, { command: true }), "page")).toBe("larger");
  for (const key of ["-", "_"]) expect(keyAction(press(key, { command: true }), "page")).toBe("smaller");
  expect(keyAction(press("+"), "page")).toBeNull();
  expect(keyAction(press("ArrowLeft", { command: true }), "page")).toBeNull();
});

describe("what has the focus comes first", () => {
  test("a button answers Space itself, and leaves the arrows to the player", () => {
    expect(keyAction(press(" "), "button")).toBeNull();
    expect(keyAction(press("ArrowRight"), "button")).toBe("forward");
  });

  test("a list of choices has the arrows and Space", () => {
    expect(keyAction(press("ArrowRight"), "choice")).toBeNull();
    expect(keyAction(press("ArrowLeft"), "choice")).toBeNull();
    expect(keyAction(press("ArrowUp"), "choice")).toBeNull();
    expect(keyAction(press("ArrowDown"), "choice")).toBeNull();
    expect(keyAction(press(" "), "choice")).toBeNull();
  });

  test("a text field has everything", () => {
    for (const key of [" ", "ArrowLeft", "Escape"]) expect(keyAction(press(key), "field")).toBeNull();
  });
});

test("nothing moves while a question waits for its answer", () => {
  for (const key of [" ", "ArrowLeft", "Escape"]) expect(keyAction(press(key), "question")).toBeNull();
  expect(keyAction(press("+", { command: true }), "question")).toBeNull();
});

test("a key held down acts once, and Alt belongs to the window", () => {
  expect(keyAction(press(" ", { repeat: true }), "page")).toBeNull();
  expect(keyAction(press("ArrowRight", { repeat: true }), "page")).toBeNull();
  expect(keyAction(press("ArrowLeft", { alt: true }), "page")).toBeNull();
});
