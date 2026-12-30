// @vitest-environment happy-dom
import { screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { version } from "../../package.json";
import { createFakeBackend, fakeOptions } from "../backend/fake";
import type { NewVersion, Problem, Updater, Updates } from "../backend/types";
import { speakOn, words } from "../words";
import { press, said, settled, setUpWindow, spoken, startApp } from "./startApp";

setUpWindow();
afterEach(() => speakOn("computer"));

/** The made-up updater, which notes what is asked of it and can be told what to say. */
function updater(newer: NewVersion = { state: "unknown" }) {
  const { updates } = createFakeBackend(fakeOptions("?fake=desk"));
  if (updates === null) throw new Error("a computer looks for newer versions");
  let tell: (updates: Updates) => void = () => undefined;
  const watched = {
    state: async () => ({ version: "0.1.7", newer }),
    onChange: (listener: (updates: Updates) => void) => {
      tell = listener;
      return () => undefined;
    },
    look: vi.fn<Updater["look"]>(async () => undefined),
    restart: vi.fn<Updater["restart"]>(async () => undefined),
    openPage: vi.fn<Updater["openPage"]>(async () => undefined),
  } satisfies Updater;
  return { ...watched, tell: (now: NewVersion) => settled(() => tell({ version: "0.1.7", newer: now })) };
}

const library = () => within(screen.getByRole("navigation", { name: "Library" }));
const about = () => within(screen.getByRole("region", { name: "About" }));
const ready = { state: "ready", version: "0.2.0" } as const;

test("one that is ready is a line at the foot of the library, with one button", async () => {
  const updates = updater();
  const app = startApp({ fake: "desk", updates });
  await screen.findByRole("button", { name: "Play" });
  await app.playback({ state: "playing", ...spoken(5) });
  expect(library().queryByText(/0\.2\.0/)).toBeNull();
  await updates.tell(ready);
  expect(library().getByText("Read Aloud 0.2.0 is ready.")).toBeTruthy();
  // The voice goes on, and nothing talks over it.
  expect(app.backend.pause).not.toHaveBeenCalled();
  expect(said().join(" ")).not.toContain("0.2.0");
  expect(updates.restart).not.toHaveBeenCalled();
  await press("Restart to update");
  expect(updates.restart).toHaveBeenCalledOnce();
  await updates.tell({ state: "restarting", version: "0.2.0" });
  expect(library().getByText("Restarting…")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Restart to update" })).toBeNull();
});

test("nothing is said of it in the library while there is nothing to do", async () => {
  const updates = updater();
  startApp({ fake: "desk", updates });
  await screen.findByRole("button", { name: "Play" });
  const before = library().getAllByRole("link").length;
  const failed = { state: "failed", problem: { kind: "offline", detail: "no route" } } as const;
  const fetching = { state: "fetching", version: "0.2.0", doneBytes: 1, totalBytes: 9 } as const;
  for (const state of [{ state: "looking" }, { state: "newest" }, fetching, failed] as const) {
    await updates.tell(state);
    expect(library().queryByText(/version|0\.2\.0|online/i)).toBeNull();
    expect(library().getAllByRole("link").length).toBe(before);
  }
  expect(screen.queryByRole("alert")).toBeNull();
  expect(updates.look).not.toHaveBeenCalled();
});

test("where the person has to get it, the button shows them where", async () => {
  const updates = updater({ state: "by-hand", version: "0.2.0", problem: null });
  startApp({ fake: "desk", updates });
  expect(await screen.findByText("Read Aloud 0.2.0 is out.")).toBeTruthy();
  await press("Get it");
  expect(updates.openPage).toHaveBeenCalledOnce();
  // Something was tried, and did not work: say so.
  const problem = { kind: "other", detail: "Permission denied" } as const;
  await updates.tell({ state: "by-hand", version: "0.2.0", problem });
  expect(library().getByText(/couldn’t be put in the place of this version/)).toBeTruthy();
  // Without a browser the address is all there is to give.
  updates.openPage.mockRejectedValueOnce({ kind: "other", detail: "no browser" });
  await press("Get it");
  expect(library().getByText(/github\.com\/brann-dev\/read-aloud\/releases/)).toBeTruthy();
});

test("Settings have the version that runs, a look, and the last answer", async () => {
  const updates = updater();
  startApp({ fake: "desk", at: "/settings", updates });
  await screen.findByRole("heading", { name: "Settings" });
  expect(about().getByText(/Version 0\.1\.7/)).toBeTruthy();
  await press("Check for updates");
  expect(updates.look).toHaveBeenCalledOnce();
  await updates.tell({ state: "looking" });
  expect(about().getByText("Looking for a newer version…")).toBeTruthy();
  await updates.tell({ state: "newest" });
  expect(about().getByText("You have the newest version.")).toBeTruthy();
  // Somebody has asked for this, so it is said.
  expect(said()).toContain("You have the newest version.");
  await updates.tell({ state: "fetching", version: "0.2.0", doneBytes: 12_000_000, totalBytes: 110_000_000 });
  expect(about().getByText("Read Aloud 0.2.0 is on its way: 12 of 110 MB")).toBeTruthy();
  await updates.tell({ state: "fetching", version: "0.2.0", doneBytes: 12_000_000, totalBytes: null });
  expect(about().getByText("Read Aloud 0.2.0 is on its way: 12 MB so far")).toBeTruthy();
  await updates.tell(ready);
  expect(about().queryByRole("button", { name: "Check for updates" })).toBeNull();
  expect(about().getByRole("button", { name: "Restart to update" })).toBeTruthy();
});

test("a look that nobody asked for says its answer in Settings, and not aloud", async () => {
  const updates = updater({ state: "looking" });
  startApp({ fake: "desk", at: "/settings", updates });
  await screen.findByRole("heading", { name: "Settings" });
  await updates.tell({ state: "newest" });
  expect(about().getByText("You have the newest version.")).toBeTruthy();
  expect(said()).not.toContain("You have the newest version.");
});

test("every failure says what to do next, and this version goes on", async () => {
  const kinds: Problem["kind"][] = ["offline", "interrupted", "damaged", "no-space", "other"];
  const seen = kinds.map((kind) => words.updates.problem(kind));
  expect(new Set(seen).size).toBe(kinds.length);
  for (const text of seen) {
    expect(text).toMatch(/^[A-Z].*\.$/);
    expect(text).not.toMatch(/signature|server|download|error|voices/i);
  }
  const updates = updater();
  startApp({ fake: "desk", at: "/settings", updates });
  await screen.findByRole("heading", { name: "Settings" });
  await press("Check for updates");
  await updates.tell({ state: "failed", problem: { kind: "offline", detail: "no route" } });
  expect(about().getByText(/^The newest version couldn’t be looked up\./)).toBeTruthy();
  await press("Check for updates");
  expect(updates.look).toHaveBeenCalledTimes(2);
});

test("a copy that was not installed looks for nothing, and a phone has nothing to look for", async () => {
  startApp({ fake: "desk", at: "/settings", updates: updater({ state: "off" }) });
  await screen.findByRole("heading", { name: "Settings" });
  expect(about().getByText(/Version 0\.1\.7/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Check for updates" })).toBeNull();
});

test("a phone has the version of the computer it shows", async () => {
  speakOn("phone");
  startApp({ fake: "desk", at: "/settings", phones: null, updates: null });
  await screen.findByRole("heading", { name: "Settings" });
  expect(about().getByText(new RegExp(`Version ${version.replaceAll(".", "\\.")}`))).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Check for updates" })).toBeNull();
});
