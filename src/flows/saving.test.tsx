// @vitest-environment happy-dom
import { fireEvent, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";

import { createFakeBackend, fakeOptions } from "../backend/fake";
import type { Saver, Saving, SavingPlan } from "../backend/types";
import { speakOn } from "../words";
import { press, row, said, settled, setUpWindow, startApp, status } from "./startApp";

setUpWindow();
afterEach(() => speakOn("computer"));

const LIGHTHOUSE = "The Lighthouse Keeper’s Notebook";
const HOUR = 60 * 60_000;
const middlemarch = { id: 3, title: "Middlemarch", chapters: 86, done: 0 };

/** The made-up saver, which notes what is asked of it and says only what the test has it say. */
function saver(fake = "desk", plan: Partial<SavingPlan> = {}) {
  const made = createFakeBackend(fakeOptions(`?fake=${fake}`)).saver;
  if (made === null) throw new Error("there is one at a computer");
  let tell: (savings: Saving[]) => void = () => undefined;
  const watched = {
    ...made,
    onChange: (listener: (savings: Saving[]) => void) => {
      tell = listener;
      return () => undefined;
    },
    plan: vi.fn(async (id: number) => ({ ...(await made.plan(id)), ...plan })),
    chooseFolder: vi.fn(made.chooseFolder),
    start: vi.fn<Saver["start"]>(async () => undefined),
    stop: vi.fn<Saver["stop"]>(async () => undefined),
    carryOn: vi.fn<Saver["carryOn"]>(async () => undefined),
    dismiss: vi.fn<Saver["dismiss"]>(async () => undefined),
    show: vi.fn<Saver["show"]>(async () => undefined),
    showPlanned: vi.fn<Saver["showPlanned"]>(async () => undefined),
  } satisfies Saver;
  return {
    ...watched,
    tell: (now: Saving[]) => settled(() => tell(now)),
    /** Without waiting for the page to be drawn again. */
    tellNow: (now: Saving[]) => tell(now),
  };
}

const dots = (title = "Middlemarch") => screen.getByRole("button", { name: `Rename, save or remove “${title}”` });
const sheet = (title = "Middlemarch") => within(screen.getByRole("dialog", { name: `Save “${title}” as MP3` }));
const list = () => within(screen.getByRole("region", { name: "Saving as MP3" }));

async function openSheet(saving: ReturnType<typeof saver>, title = "Middlemarch") {
  const app = startApp({ fake: "desk", saver: saving });
  await screen.findByRole("heading", { name: LIGHTHOUSE });
  await press(`Rename, save or remove “${title}”`);
  await press("Save as MP3");
  return app;
}

async function startSaving(saving: ReturnType<typeof saver>, now: Saving[]) {
  const app = startApp({ fake: "desk", saver: { ...saving, state: async () => now } });
  await screen.findByRole("heading", { name: LIGHTHOUSE });
  return app;
}

const running = (doneMs: number, leftMs: number | null = 2 * HOUR): Saving => ({
  ...middlemarch,
  state: "running",
  chapter: Math.floor((doneMs / 1000) * 86),
  doneMs,
  wholeMs: 1000,
  leftMs,
});

describe("the sheet", () => {
  test("says what is made, where and by whom, and one press begins it", async () => {
    const saving = saver();
    await openSheet(saving);
    const text = screen.getByRole("dialog").textContent;
    expect(text).toContain("A folder “Middlemarch” with 86 files, one for each chapter.");
    expect(text).toContain("Music/home/ruth/Music");
    expect(text).toContain("Heart, at normal speed");
    expect(text).toMatch(/31 h 20 min, about 1\.4 GB/);
    expect(text).toMatch(/About 4 h/);
    const save = sheet().getByRole("button", { name: "Save" });
    expect(document.activeElement).toBe(save);
    await settled(() => fireEvent.click(save));
    expect(saving.start).toHaveBeenCalledExactlyOnceWith(3);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(dots());
    expect(status()).toBe("Saving as MP3: Middlemarch");
  });

  test("a text without chapters is one file", async () => {
    await openSheet(saver(), LIGHTHOUSE);
    expect(sheet(LIGHTHOUSE).getByText(`One file, “${LIGHTHOUSE}.mp3”.`)).toBeTruthy();
  });

  test("before the computer has spoken it does not pretend to know how long it takes", async () => {
    await openSheet(saver("desk", { takesMs: null }));
    expect(sheet().getByText(/^You will see once it has begun/)).toBeTruthy();
  });

  test("of something short it says that it is short", async () => {
    await openSheet(saver("desk", { takesMs: null }), LIGHTHOUSE);
    expect(sheet(LIGHTHOUSE).getByText(/^A few minutes at most/)).toBeTruthy();
  });

  test("another folder is chosen in the system's window, and shown", async () => {
    const saving = saver();
    await openSheet(saving);
    await press("Choose another folder");
    expect(saving.chooseFolder).toHaveBeenCalledExactlyOnceWith("Where to save it");
    expect(sheet().getByText("WALKMAN")).toBeTruthy();
    expect(saving.start).not.toHaveBeenCalled();
  });

  test("a window that is closed again changes nothing", async () => {
    const saving = saver();
    saving.chooseFolder.mockResolvedValue(false);
    await openSheet(saving);
    await press("Choose another folder");
    expect(saving.plan).toHaveBeenCalledOnce();
    expect(sheet().getByText("Music")).toBeTruthy();
  });

  test("files in another voice are replaced only by a button that says so", async () => {
    const saving = saver("desk,there-other-voice");
    await openSheet(saving);
    expect(sheet().getByText(/^The 86 files that are there are read by Emma\./)).toBeTruthy();
    expect(sheet().queryByRole("button", { name: "Save" })).toBeNull();
    await press("Replace them");
    expect(saving.start).toHaveBeenCalledExactlyOnceWith(3);
  });

  test("what is there already is not made again", async () => {
    const saving = saver("desk,there-some");
    await openSheet(saving);
    expect(sheet().getByText(/^12 of the 86 files are there already/)).toBeTruthy();
    await press("Carry on");
    expect(saving.start).toHaveBeenCalledExactlyOnceWith(3);
  });

  test("when everything is there it leads to it", async () => {
    const saving = saver("desk,there-all");
    await openSheet(saving);
    expect(sheet().getByText("All 86 files are there already.")).toBeTruthy();
    await press("Show in folder");
    expect(saving.showPlanned).toHaveBeenCalledExactlyOnceWith(3);
    expect(saving.start).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test.each([
    ["there-something-else", /^There is something else called “Middlemarch” in that folder/],
    ["there-no-folder", /^That folder can’t be reached/],
  ])("with %s it says so, and offers another folder first", async (fake, says) => {
    const saving = saver(`desk,${fake}`);
    await openSheet(saving);
    expect(sheet().getByText(says)).toBeTruthy();
    const save = sheet().getByRole("button", { name: "Save" });
    expect(save.getAttribute("aria-disabled")).toBe("true");
    await settled(() => fireEvent.click(save));
    expect(saving.start).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(sheet().getByRole("button", { name: "Choose another folder" }));
    await press("Choose another folder");
    await press("Save");
    expect(saving.start).toHaveBeenCalledOnce();
  });

  test("a refusal is said in the sheet, which stays", async () => {
    const saving = saver();
    saving.start.mockRejectedValue({ kind: "folder-gone", detail: "made up" });
    await openSheet(saving);
    await press("Save");
    expect(sheet().getByRole("alert").textContent).toContain("That folder can’t be reached.");
  });

  test("Cancel does nothing and puts the keyboard back", async () => {
    const saving = saver();
    await openSheet(saving);
    await press("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(dots());
    expect(saving.start).not.toHaveBeenCalled();
  });
});

describe("at the foot of the library", () => {
  test("nothing stands there while nothing is saved", async () => {
    await startSaving(saver(), []);
    expect(screen.queryByRole("region", { name: "Saving as MP3" })).toBeNull();
  });

  test("it says how far it is and what comes next, and can be stopped", async () => {
    const saving = saver();
    await startSaving(saving, []);
    const knife = { id: 4, title: "How to Sharpen a Chef’s Knife", chapters: 1, done: 0 };
    await saving.tell([
      { ...middlemarch, done: 2, state: "running", chapter: 2, doneMs: 30, wholeMs: 1000, leftMs: 4 * HOUR },
      { ...knife, state: "waiting" },
    ]);
    const [first, second] = list().getAllByRole("listitem");
    expect(first?.textContent).toBe("MiddlemarchSaving chapter 3 of 86About 4 h leftStop");
    expect(second?.textContent).toBe("How to Sharpen a Chef’s KnifeComes nextStop");
    const bar = list().getByRole("progressbar", { name: "Middlemarch" });
    expect(bar.getAttribute("aria-valuenow")).toBe("3");
    expect(bar.getAttribute("aria-valuetext")).toBe("Saving chapter 3 of 86. About 4 h left");
    await press("Stop saving “Middlemarch”");
    expect(saving.stop).toHaveBeenCalledExactlyOnceWith(3);
  });

  test("the row of the book offers to stop it, and not to save it once more", async () => {
    const saving = saver();
    await startSaving(saving, [running(30)]);
    await press("Rename, save or remove “Middlemarch”");
    expect(screen.queryByRole("button", { name: "Save as MP3" })).toBeNull();
    await press("Stop saving");
    expect(saving.stop).toHaveBeenCalledExactlyOnceWith(3);
    expect(document.activeElement).toBe(dots());
  });

  test("what waits says for what", async () => {
    const saving = saver();
    const app = startApp({
      fake: "desk",
      setup: { state: "downloading", doneBytes: 1, totalBytes: 2 },
      saver: { ...saving, state: async () => [{ ...middlemarch, state: "waiting" }] },
    });
    await screen.findByText("Waiting for the voices");
    await app.setup({ state: "ready" });
    expect(list().getByText("Begins in a moment")).toBeTruthy();
  });

  test("one that was stopped says what is there, and is carried on or cleared away", async () => {
    const saving = saver();
    await startSaving(saving, [running(30)]);
    await saving.tell([{ ...middlemarch, done: 12, state: "stopped" }]);
    expect(list().getByText("Stopped. 12 of 86 chapters are saved.")).toBeTruthy();
    expect(status()).toBe("Stopped saving: Middlemarch");
    await press("Carry on saving “Middlemarch”");
    expect(saving.carryOn).toHaveBeenCalledExactlyOnceWith(3);
    await press("Take “Middlemarch” off this list. The files stay.");
    expect(saving.dismiss).toHaveBeenCalledExactlyOnceWith(3);
  });

  test("when it is there it says what to do with it, and leads to it", async () => {
    const saving = saver();
    await startSaving(saving, [running(900)]);
    await saving.tell([{ ...middlemarch, done: 86, state: "finished", audioMs: 31 * HOUR }]);
    expect(list().getByText("Saved. 86 files, 31 h 0 min")).toBeTruthy();
    expect(list().getByText(/^Copy the folder to your phone or music player/)).toBeTruthy();
    expect(status()).toBe("Saved: Middlemarch");
    await press("Show “Middlemarch” in its folder");
    expect(saving.show).toHaveBeenCalledExactlyOnceWith(3);
  });

  test("what goes on stands above what is done with, which is short then", async () => {
    const saving = saver();
    const done = { id: 4, title: "How to Sharpen a Chef’s Knife", chapters: 1, done: 1, audioMs: HOUR };
    const stopped = { id: 1, title: "Notes for Saturday", chapters: 1, done: 0 };
    await startSaving(saving, [
      { ...done, state: "finished" },
      { ...stopped, state: "stopped" },
      running(30),
      { id: 2, title: "Tenancy agreement 2026", chapters: 1, done: 0, state: "waiting" },
    ]);
    const titles = () => list().getAllByRole("listitem").map((line) => line.dataset.id);
    expect(titles()).toEqual(["3", "2", "1", "4"]);
    expect(list().queryByText(/to take it along/)).toBeNull();
    await saving.tell([{ ...done, state: "finished" }, { ...middlemarch, done: 86, state: "finished", audioMs: HOUR }]);
    expect(list().getAllByText(/to take it along/)).toHaveLength(1);
  });

  test("files that have gone since are said to be gone", async () => {
    const saving = saver();
    saving.show.mockRejectedValue({ kind: "folder-gone", detail: "made up" });
    await startSaving(saving, [{ ...middlemarch, done: 86, state: "finished", audioMs: HOUR }]);
    await press("Show “Middlemarch” in its folder");
    expect(list().getByRole("alert").textContent).toContain("That folder can’t be reached.");
  });

  test("a full disk is said with what is not lost, and it can go on or go elsewhere", async () => {
    const saving = saver();
    await startSaving(saving, [running(400)]);
    const problem = { kind: "no-space", detail: "made up" } as const;
    await saving.tell([{ ...middlemarch, done: 40, state: "failed", problem }]);
    expect(list().getByText(/^There is no room left on that disk/)).toBeTruthy();
    expect(status()).toMatch(/^Middlemarch: There is no room left/);
    await press("Try again to save “Middlemarch”");
    expect(saving.carryOn).toHaveBeenCalledExactlyOnceWith(3);
    await press("Choose another folder for “Middlemarch”");
    expect(sheet().getByText("Music")).toBeTruthy();
  });

  test("voices that lack their graphics card say so, and another folder is no way out", async () => {
    const saving = saver();
    await startSaving(saving, [running(400)]);
    const problem = { kind: "card-busy", detail: "made up" } as const;
    await saving.tell([{ ...middlemarch, done: 40, state: "failed", problem }]);
    expect(list().getByText(/^These voices need the graphics card\. Something else is using/)).toBeTruthy();
    expect(list().queryByRole("button", { name: /^Choose another folder/ })).toBeNull();
    await press("Try again to save “Middlemarch”");
    expect(saving.carryOn).toHaveBeenCalledExactlyOnceWith(3);
  });

  test("the last line that is cleared leaves the keyboard on what stands under it", async () => {
    const saving = saver();
    await startSaving(saving, [{ ...middlemarch, done: 86, state: "finished", audioMs: HOUR }]);
    const clear = screen.getByRole("button", { name: /^Take “Middlemarch” off this list/ });
    clear.focus();
    await saving.tell([]);
    expect(document.activeElement).toBe(screen.getByRole("link", { name: "Listen on my phone" }));
  });

  test("the keyboard stays on the line of what is carried on, or goes into another folder", async () => {
    const saving = saver();
    const other = { id: 4, title: "How to Sharpen a Chef’s Knife", chapters: 1, done: 0, state: "waiting" } as const;
    const problem = { kind: "no-space", detail: "made up" } as const;
    const failed: Saving = { ...middlemarch, done: 40, state: "failed", problem };
    await startSaving(saving, [failed, other]);
    screen.getByRole("button", { name: "Try again to save “Middlemarch”" }).focus();
    await press("Try again to save “Middlemarch”");
    // It has gone to the end of the line.
    await saving.tell([other, { ...middlemarch, done: 40, state: "waiting" }]);
    const stop = () => screen.getByRole("button", { name: "Stop saving “Middlemarch”" });
    expect(document.activeElement).toBe(stop());

    await saving.tell([failed]);
    await press("Choose another folder for “Middlemarch”");
    saving.start.mockImplementation(async () => saving.tellNow([{ ...middlemarch, state: "waiting" }]));
    await press("Save");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(stop());
  });

  test("a screen reader is told of each quarter, and not of every step", async () => {
    vi.useFakeTimers({ toFake: ["performance"] });
    const saving = saver();
    await startSaving(saving, [running(10)]);
    // Only what is said of the saving: "Ready to play" comes when the start is over, at any moment.
    const ofIt = () => said().filter((text) => text.startsWith("Middlemarch"));
    const begun = ofIt().length;
    for (const share of [100, 200, 240]) await saving.tell([running(share)]);
    expect(ofIt()).toHaveLength(begun);
    vi.advanceTimersByTime(61_000);
    await saving.tell([running(260)]);
    expect(status()).toBe("Middlemarch: a quarter of it is saved. About 2 h left.");
    // The next one comes within the same minute: it is left out.
    await saving.tell([running(510)]);
    expect(status()).toMatch(/a quarter/);
    vi.advanceTimersByTime(61_000);
    await saving.tell([running(760, null)]);
    expect(status()).toBe("Middlemarch: three quarters of it is saved.");
    vi.useRealTimers();
  });

  test("what was there when the app was opened is not news", async () => {
    await startSaving(saver(), [{ ...middlemarch, done: 86, state: "finished", audioMs: HOUR }]);
    expect(said().join(" ")).not.toContain("Saved");
  });
});

test("removing a book that is being saved says that this stops too", async () => {
  await startSaving(saver(), [running(30)]);
  await press("Rename, save or remove “Middlemarch”");
  await press("Remove");
  expect(screen.getByRole("dialog").textContent).toContain("Saving it as MP3 stops too.");
});

test("on a phone there is nothing of it", async () => {
  speakOn("phone");
  startApp({ fake: "desk", phones: null, saver: null });
  await screen.findByRole("button", { name: "Play" });
  expect(row("Middlemarch")).toBeTruthy();
  await press("Rename or remove “Middlemarch”");
  expect(screen.queryByRole("button", { name: /MP3/ })).toBeNull();
});
