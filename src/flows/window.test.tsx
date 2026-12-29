// @vitest-environment happy-dom
import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";

import type { Backend } from "../backend/types";
import { makeNarrow, press, row, settled, setUpWindow, spoken, startApp } from "./startApp";

setUpWindow();

const pane = () => document.querySelector<HTMLElement>("[data-pane]")?.dataset["pane"];

describe("a narrow window", () => {
  test("shows the text or the library, with a way from each to the other", async () => {
    makeNarrow(true);
    const app = startApp({ fake: "desk" });
    await screen.findByRole("heading", { name: "The Lighthouse Keeper’s Notebook" });
    expect(pane()).toBe("page");
    await app.playback({ state: "playing", ...spoken(5) });
    await press("Library", "link");
    expect(pane()).toBe("library");
    expect(app.backend.pause).not.toHaveBeenCalled();
    await settled(() => fireEvent.click(row("Middlemarch")));
    expect(pane()).toBe("page");
    expect(screen.getByRole("heading", { name: "Middlemarch" })).toBeTruthy();
    expect(screen.getByText(/will keep its place/)).toBeTruthy();
  });

  test("with an empty library asks for the first thing, with a way to the settings", async () => {
    makeNarrow(true);
    startApp();
    await screen.findByRole("heading", { name: "What would you like to hear?" });
    expect(pane()).toBe("page");
    expect(screen.getAllByRole("link", { name: "Settings" })).toHaveLength(2);
  });

  test("several files that were dropped are shown where they went", async () => {
    makeNarrow(true);
    const app = startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "Play" });
    const files = [new File(["One."], "one.txt"), new File(["Two."], "two.txt")];
    const drop = new Event("drop", { bubbles: true, cancelable: true });
    Object.defineProperty(drop, "dataTransfer", { value: { types: ["Files"], files } });
    await settled(() => fireEvent(document.body, drop));
    expect(pane()).toBe("library");
    expect(app.path()).toBe("/library");
  });
});

test("a wide window has the text beside the library, also at the library's own address", async () => {
  const app = startApp({ fake: "desk", at: "/library" });
  await screen.findByRole("heading", { name: "The Lighthouse Keeper’s Notebook" });
  expect(app.path()).toBe("/read/5");
});

test.each(["/read/77", "/read/nothing", "/nowhere"])("an address that is none: %s", async (at) => {
  const app = startApp({ fake: "desk", at });
  await screen.findByRole("heading", { name: "The Lighthouse Keeper’s Notebook" });
  expect(app.path()).toBe("/read/5");
});

test("a backend that does not answer is a page with a way on, not an empty window", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const library = vi.fn<Backend["library"]>();
  library.mockRejectedValueOnce(new Error("the window has no backend"));
  library.mockResolvedValue({ entries: [], lastOpened: null, problem: null });
  startApp({ library });
  expect(await screen.findByText("the window has no backend")).toBeTruthy();
  await press("Try again");
  expect(await screen.findByRole("heading", { name: "What would you like to hear?" })).toBeTruthy();
  vi.restoreAllMocks();
});
