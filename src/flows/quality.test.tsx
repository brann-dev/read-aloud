// @vitest-environment happy-dom
import { act, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { Level, Quality, QualityChooser } from "../backend/types";
import { place, press, said, setUpWindow, spoken, startApp, status } from "./startApp";

setUpWindow();

const standard: Level = {
  id: "standard",
  bytes: 99_000_000,
  marksWords: true,
  keepsUp: { normal: "well", double: "well", measured: true },
  state: "here",
};
const absent: Level = {
  id: "better",
  bytes: 325_532_171,
  marksWords: true,
  keepsUp: { normal: "well", double: "well", measured: false },
  state: "absent",
};
const { state: _, ...better } = absent;
const here: Level = { ...better, state: "here" };

const only = (level: Level, more: Partial<Quality> = {}): Quality => ({
  levels: [standard, level],
  using: "standard",
  next: null,
  goBackTo: null,
  ...more,
});

/** The app on a computer whose voice qualities the test tells of. */
function startWith(quality: Quality, options: Parameters<typeof startApp>[0] = {}) {
  let tell: (quality: Quality) => void = () => undefined;
  const chooser = {
    state: vi.fn(async () => quality),
    onChange: (listener: (quality: Quality) => void) => {
      tell = listener;
      return () => undefined;
    },
    choose: vi.fn<QualityChooser["choose"]>(async () => undefined),
    stop: vi.fn<QualityChooser["stop"]>(async () => undefined),
    remove: vi.fn<QualityChooser["remove"]>(async () => undefined),
    sample: vi.fn<QualityChooser["sample"]>(async () => undefined),
    find: vi.fn<QualityChooser["find"]>(async () => undefined),
    stay: vi.fn<QualityChooser["stay"]>(async () => undefined),
  };
  const app = startApp({ fake: "desk", at: "/settings", quality: chooser, ...options });
  const told = async (next: Quality): Promise<void> => {
    await act(async () => tell(next));
    await act(() => new Promise((resolve) => setTimeout(resolve)));
  };
  return { ...app, chooser, told };
}

const section = () => screen.findByRole("region", { name: "Voice quality" });
const parts = () => screen.getAllByRole("heading", { level: 2 }).map((title) => title.textContent);
const radio = (name: string) => screen.getByRole<HTMLInputElement>("radio", { name });
const button = (name: string | RegExp) => screen.queryByRole("button", { name });

test("says of each what it is, what it costs and whether this computer keeps up, before anything is fetched", async () => {
  const { chooser } = startWith(only(absent));
  const text = (await section()).textContent ?? "";
  expect(text).toContain("Comes with Read Aloud, and suits every computer.");
  expect(text).toContain("The same voices in full detail.");
  expect(text).toContain("This computer keeps up with it well, also at 2×.");
  expect(text).toContain("This computer should keep up with it well, also at 2×.");
  expect(text).toContain("Get it (326 MB)");
  // An estimate is called one.
  expect(text).toContain("is an estimate, from how fast this computer speaks now.");
  expect(radio("Standard").checked).toBe(true);
  // It cannot be chosen by the arrow keys: that would begin to download it.
  expect(radio("Better").disabled).toBe(true);
  expect(chooser.find).toHaveBeenCalledOnce();
  expect(chooser.choose).not.toHaveBeenCalled();
});

test("no words of the trade are on the page, in any state", async () => {
  const problem = { kind: "damaged", detail: "sha256" } as const;
  const app = startWith(only({ ...absent, keepsUp: null }));
  await section();
  for (const level of [
    absent,
    { ...better, state: "fetching", doneBytes: 1 } as const,
    { ...better, state: "stopped", doneBytes: 1, problem } as const,
    here,
  ]) {
    await app.told(only(level));
    const shown = document.body.innerHTML;
    expect(shown).not.toMatch(/\b(model|inference|GPU|engine|precision|bits?|quantized|cache)\b/i);
  }
});

test("is measured first where nothing is known of this computer", async () => {
  const unknown = { ...standard, keepsUp: null };
  const { told } = startWith({ ...only(absent), levels: [unknown, { ...absent, keepsUp: null }] });
  expect((await section()).textContent).toContain("Finding out how fast this computer is…");
  await told(only(absent));
  expect((await section()).textContent).not.toContain("Finding out");
});

test("the better one is fetched, can be stopped and carried on, and is used when it is here", async () => {
  const { chooser, told } = startWith(only(absent));
  await press("Get Better");
  expect(chooser.choose).toHaveBeenCalledExactlyOnceWith("better");
  const main = document.activeElement;

  await told(only({ ...better, state: "fetching", doneBytes: 120_000_000 }, { next: "better" }));
  const text = (await section()).textContent;
  expect(text).toContain("On its way: 120 of 326 MB. It is used as soon as it is here.");
  expect(screen.getByRole("progressbar", { name: "Getting Better" }).getAttribute("aria-valuenow")).toBe("37");
  await press("Stop getting Better");
  expect(chooser.stop).toHaveBeenCalledExactlyOnceWith("better");

  await told(only({ ...better, state: "stopped", doneBytes: 120_000_000, problem: null }));
  expect((await section()).textContent).toContain("120 of 326 MB are here.");
  expect(button("Remove Better")).toBeTruthy();
  await press("Carry on getting Better");
  expect(chooser.choose).toHaveBeenCalledTimes(2);

  await told(only(here, { using: "better" }));
  expect(radio("Better").checked).toBe(true);
  expect(status()).toBe("Better is in use now");
  // It was the same button all the time, so that the keyboard does not lose it.
  if (main !== document.body) expect(main?.isConnected).toBe(true);
});

test("one that is here is chosen like a voice, and gets ready", async () => {
  const { chooser, told } = startWith(only(here));
  await section();
  await press("Better", "radio");
  expect(chooser.choose).toHaveBeenCalledExactlyOnceWith("better");
  await told(only(here, { next: "better" }));
  expect(radio("Better").checked).toBe(true);
  expect((await section()).textContent).toContain("Getting it ready…");
  expect(chooser.find).toHaveBeenCalledOnce();
  // What was an estimate of it can be measured when it is in use.
  await told(only(here, { using: "better" }));
  expect(chooser.find).toHaveBeenCalledTimes(2);
});

test("what went wrong is said with what to do next", async () => {
  const { chooser, told } = startWith(only(absent));
  await press("Get Better");
  const stopped = (kind: "offline" | "no-space" | "damaged", doneBytes: number) =>
    told(only({ ...better, state: "stopped", doneBytes, problem: { kind, detail: "x" } }));
  await stopped("offline", 0);
  expect((await section()).textContent).toContain("Check that this computer is online.");
  expect(status()).toContain("It couldn’t be downloaded.");
  expect(button("Remove Better"), "there is nothing of it here").toBeNull();
  await press("Try again to get Better");
  expect(chooser.choose).toHaveBeenCalledTimes(2);
  await stopped("no-space", 9_000_000);
  expect((await section()).textContent).toContain("There isn’t enough free space for it (326 MB needed).");
  expect(button("Remove Better")).toBeTruthy();
  await stopped("damaged", 0);
  expect((await section()).textContent).toContain("It was damaged, so it was thrown away.");
});

test("removing it asks first, and says what reads on", async () => {
  const { chooser, told } = startWith(only(here, { using: "better" }));
  await section();
  expect(button("Remove Standard"), "it is always there").toBeNull();
  await press("Remove Better");
  const question = within(screen.getByRole("dialog", { name: "Remove Better from this computer?" }));
  expect(screen.getByRole("dialog").textContent).toContain("That gives back 326 MB.");
  expect(screen.getByRole("dialog").textContent).toContain("Reading goes on in Standard.");
  // First, so that a key pressed by accident keeps it.
  expect(question.getAllByRole("button")[0]?.textContent).toBe("Keep it");
  await press("Keep it");
  expect(chooser.remove).not.toHaveBeenCalled();
  await press("Remove Better");
  await press("Remove");
  expect(chooser.remove).toHaveBeenCalledExactlyOnceWith("better");
  await told(only(absent));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(said()).toContain("Removed: Better");
  expect(said()).toContain("Standard is in use now");
});

test("one that something is still to be saved in is not removed, and the question says why", async () => {
  const { chooser } = startWith(only(here));
  chooser.remove.mockRejectedValue({ kind: "still-needed", detail: "x" });
  await press("Remove Better");
  await press("Remove");
  expect(screen.getByRole("dialog").textContent).toContain("Something is still to be saved as MP3 in this quality.");
});

test("each can be heard, also before it is here", async () => {
  const { chooser, sample } = startWith(only(absent));
  await press("Play a sample in Better quality");
  expect(chooser.sample).toHaveBeenCalledExactlyOnceWith("better");
  await sample("better");
  expect(button("Stop the sample in Better quality")).toBeTruthy();
  // The voices have samples of their own.
  expect(button("Play a sample of Heart")).toBeTruthy();
});

test("while the first voices are on their way there is nothing to choose yet", async () => {
  const setup = { state: "downloading", doneBytes: 1, totalBytes: 99_000_000 } as const;
  const { chooser } = startWith(only(absent), { setup });
  expect((await section()).textContent).toContain("once the voices are here");
  expect(button("Get Better")).toBeNull();
  expect(chooser.find).not.toHaveBeenCalled();
});

test("on a phone there is no such choice", async () => {
  startApp({ fake: "desk", at: "/settings", quality: null });
  await screen.findByRole("region", { name: "Voice" });
  expect(screen.queryByRole("region", { name: "Voice quality" })).toBeNull();
});

const player = () => screen.getByRole("region", { name: "Player" });

test("the player says when this computer does not keep up, and leads back", async () => {
  const using = only(here, { using: "better" });
  const { chooser, told, playback } = startWith(using, { at: "/" });
  await screen.findByRole("button", { name: "Play" });
  await playback({ state: "playing", ...spoken(5) });
  expect(player().textContent).not.toContain("keep up");
  await told({ ...using, goBackTo: "standard" });
  await playback({ state: "preparing", ...place(6) });
  expect(player().textContent).toContain("This computer doesn’t keep up with Better.");
  await press("Go back to Standard");
  expect(chooser.choose).toHaveBeenCalledExactlyOnceWith("standard");
  // On a computer that is this slow it takes some seconds.
  await told({ ...using, goBackTo: "standard", next: "standard" });
  expect(player().textContent).toContain("Going back to Standard…");
  expect(button("Go back to Standard")).toBeNull();
  await told(only(here));
  expect(player().textContent).not.toContain("keep up");
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Pause" }));
});

test("whoever would rather wait says so once", async () => {
  const using = only(here, { using: "better", goBackTo: "standard" });
  const { chooser, told } = startWith(using, { at: "/" });
  await press("Stay with Better");
  expect(chooser.stay).toHaveBeenCalledOnce();
  expect(chooser.choose).not.toHaveBeenCalled();
  await told({ ...using, goBackTo: null });
  expect(player().textContent).not.toContain("keep up");
});

test("a book is saved in the quality that is in use, and the sheet says which one is replaced", async () => {
  const plan = {
    folder: { name: "Music", path: "/home/ruth/Music" },
    name: "Middlemarch",
    chapters: 86,
    there: 0,
    replaces: { files: 86, voices: ["af_heart"], levels: ["standard" as const] },
    voice: "af_heart",
    level: "better" as const,
    estimatedMs: 60_000,
    bytes: 1,
    takesMs: 1000,
    problem: null,
  };
  const app = startApp({ fake: "desk,better" });
  if (app.backend.saver === null) throw new Error("the computer saves");
  app.backend.saver.plan = async () => plan;
  await press(/^Rename, save or remove “Middlemarch”/);
  await press("Save as MP3");
  const sheet = await screen.findByRole("dialog");
  await within(sheet).findByText(/in Better quality\./);
  expect(sheet.textContent).toContain("The 86 files that are there are in Standard quality.");
});

test("in the settings it comes after the voices, and before how words are said", async () => {
  startWith(only(absent));
  await section();
  expect(parts().slice(0, 4)).toEqual(["Voice", "Voice quality", "How words are said", "Text size"]);
});
