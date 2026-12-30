// @vitest-environment happy-dom
import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, test } from "vitest";

import type { Entry } from "../backend/types";
import {
  place,
  press,
  pressKey,
  row,
  sentence,
  settled,
  setUpWindow,
  spoken,
  startApp,
  status,
} from "./startApp";

setUpWindow();

const LIGHTHOUSE = "The Lighthouse Keeper’s Notebook";
const pick = (title: string) => settled(() => fireEvent.click(row(title)));
const heading = (name: string | RegExp) => screen.queryByRole("heading", { name });

async function startDesk(options: Parameters<typeof startApp>[0] = {}) {
  const app = startApp({ fake: "desk", ...options });
  await screen.findByRole("heading", { name: LIGHTHOUSE });
  return app;
}

/** Middlemarch is being read, and the Lighthouse is on the page. */
async function startElsewhere() {
  const app = await startDesk();
  await pick("Middlemarch");
  await app.playback({ state: "playing", ...spoken(0, 3) });
  await pick(LIGHTHOUSE);
  return app;
}

describe("the column", () => {
  test("lists what there is, newest first, and where the listener is in each", async () => {
    await startDesk();
    const rows = within(screen.getByRole("navigation", { name: "Library" }))
      .getAllByRole("listitem")
      .map((item) => within(item).getByRole("link").textContent);
    expect(rows).toEqual([
      expect.stringMatching(/Notebook6 minPasted text\d min \d\d left$/),
      "How to Sharpen a Chef’s Knife11 minseriouseats.comNot started",
      "Middlemarch31 h 20 minEPUB, George EliotChapter 4 of 86",
      "Tenancy agreement 202624 minPDFFinished",
      "Notes for Saturday3 minWordNot started",
    ]);
  });

  test("an entry that is chosen does not jump to the top under the hand", async () => {
    await startDesk();
    const order = () => screen.getAllByRole("listitem").map((item) => item.textContent?.slice(0, 9));
    const before = order();
    await pick("Notes for Saturday");
    expect(order()).toEqual(before);
  });

  test("says which one is being read, in words too", async () => {
    const app = await startDesk();
    await app.playback({ state: "playing", ...spoken(5) });
    expect(row(LIGHTHOUSE).textContent).toMatch(/Playing, \d min \d\d left$/);
    await pick("Middlemarch");
    expect(row("Middlemarch").textContent).toMatch(/Chapter 4 of 86$/);
  });

  test("the one in the player has as much left there as here, also while it is paused", async () => {
    await startDesk();
    const left = /\d min \d\d left/;
    const inPlayer = screen.getByRole("region", { name: "Player" }).textContent?.match(left)?.[0];
    expect(row(LIGHTHOUSE).textContent?.match(left)?.[0]).toBe(inPlayer);
  });

  test("a problem with the whole library is said above it", async () => {
    await startDesk({ fake: "desk-damaged" });
    expect(screen.getByText(/^Your library was damaged/)).toBeTruthy();
  });

  test("a library that cannot be saved says what that means, and why on request", async () => {
    await startDesk({ trouble: { kind: "other", detail: "disk I/O error" } });
    expect(screen.getByText(/^Your library can’t be saved just now/)).toBeTruthy();
    expect(screen.getByText("disk I/O error").closest("details")?.open).toBe(false);
  });
});

describe("looking and listening", () => {
  test("with nothing sounding, what is chosen is also what Play plays", async () => {
    const app = await startDesk();
    await pick("Middlemarch");
    expect(app.backend.open).toHaveBeenLastCalledWith(3);
    expect(heading("Chapter 4")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Listen to this/ })).toBeNull();
    await press("Play");
    expect(app.backend.play).toHaveBeenCalledExactlyOnceWith(place(0, 3));
  });

  test("while something sounds it goes on, and the text offers to be listened to", async () => {
    const app = await startElsewhere();
    expect(app.backend.open).toHaveBeenLastCalledWith(3);
    expect(app.backend.pause).not.toHaveBeenCalled();
    expect(heading(LIGHTHOUSE)).toBeTruthy();
    // Nothing in this text is marked: the voice is not in it.
    expect(document.querySelectorAll("[data-sentence][aria-current]")).toHaveLength(0);
    expect(screen.getByText("Middlemarch will keep its place.")).toBeTruthy();
    expect(row("Middlemarch").textContent).toMatch(/Playing, chapter 4 of 86$/);

    await press("Listen to this");
    expect(app.backend.open).toHaveBeenLastCalledWith(5);
    expect(app.backend.play).toHaveBeenCalledExactlyOnceWith(undefined);
    expect(screen.queryByRole("button", { name: "Listen to this" })).toBeNull();
  });

  test("a pause does not put the text on the page into the player", async () => {
    const app = await startElsewhere();
    await app.playback({ state: "paused", ...spoken(0, 3) });
    expect(app.backend.open).toHaveBeenLastCalledWith(3);
    await press("Play");
    expect(app.backend.play).toHaveBeenCalledExactlyOnceWith(undefined);
    expect(screen.getByRole("button", { name: "Listen to this" })).toBeTruthy();
    // Choosing it once more does: nothing is sounding now.
    await pick(LIGHTHOUSE);
    expect(app.backend.open).toHaveBeenLastCalledWith(5);
  });

  test("a sentence that is pressed is read from, in whatever document it is", async () => {
    const app = await startElsewhere();
    await settled(() => fireEvent.click(sentence("It did, of course.")));
    expect(app.backend.open).toHaveBeenLastCalledWith(5);
    expect(app.backend.play).toHaveBeenCalledExactlyOnceWith(place(8));
  });

  test("the player says what is being read, and leads to it", async () => {
    const app = await startElsewhere();
    await press(/^Middlemarch, Chapter 4 of 86. Show the text$/, "link");
    expect(app.path()).toBe("/read/3");
    const [read] = document.querySelectorAll("[data-sentence][aria-current]");
    expect(read?.textContent).toMatch(/^“Sir James/);
  });
});

describe("an entry", () => {
  const named = async (id: number, backend: ReturnType<typeof startApp>["backend"]) =>
    (await backend.library()).entries.find((entry: Entry) => entry.id === id)?.title;

  test("is renamed in its row", async () => {
    const app = await startDesk();
    await press("Rename, save or remove “Middlemarch”");
    await press("Rename");
    const field = screen.getByLabelText<HTMLInputElement>("Title");
    expect(document.activeElement).toBe(field);
    expect(field.value).toBe("Middlemarch");
    await settled(() => fireEvent.change(field, { target: { value: " Dorothea " } }));
    await press("Save");
    expect(await named(3, app.backend)).toBe("Dorothea");
    expect(row("Dorothea")).toBeTruthy();
    expect(screen.queryByLabelText("Title")).toBeNull();
  });

  test("keeps its name when renaming is given up, or the field is emptied", async () => {
    const app = await startDesk();
    for (const leave of [() => pressKey("Escape"), () => press("Save")]) {
      await press("Rename, save or remove “Middlemarch”");
      await press("Rename");
      const field = screen.getByLabelText("Title");
      await settled(() => fireEvent.change(field, { target: { value: "" } }));
      await leave();
      expect(screen.queryByLabelText("Title")).toBeNull();
      expect(await named(3, app.backend)).toBe("Middlemarch");
    }
  });

  test("Escape puts Rename and Remove away again, from the three dots too", async () => {
    await startDesk();
    const dots = screen.getByRole("button", { name: "Rename, save or remove “Middlemarch”" });
    for (const from of [() => dots, () => screen.getByRole("button", { name: "Remove" })]) {
      await press("Rename, save or remove “Middlemarch”");
      expect(dots.getAttribute("aria-expanded")).toBe("true");
      await settled(() => fireEvent.keyDown(from(), { key: "Escape" }));
      expect(dots.getAttribute("aria-expanded")).toBe("false");
      expect(screen.queryByRole("button", { name: "Remove" })).toBeNull();
      expect(document.activeElement).toBe(dots);
    }
  });

  test("is removed only after a question that names it", async () => {
    const app = await startDesk();
    await press("Rename, save or remove “Middlemarch”");
    await press("Remove");
    const question = () =>
      within(screen.getByRole("dialog", { name: "Remove “Middlemarch” from the library?" }));
    // The keys do nothing meanwhile.
    await pressKey("ArrowRight");
    expect(app.backend.play).not.toHaveBeenCalled();
    await settled(() => fireEvent.click(question().getByRole("button", { name: "Keep it" })));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(row("Middlemarch")).toBeTruthy();

    await press("Rename, save or remove “Middlemarch”");
    await press("Remove");
    await settled(() => fireEvent.click(question().getByRole("button", { name: "Remove" })));
    expect(screen.queryByRole("link", { name: /^Middlemarch/ })).toBeNull();
    expect(status()).toBe("Removed: Middlemarch");
  });

  test("that was on the page gives its place to another", async () => {
    await startDesk();
    await press(`Rename, save or remove “${LIGHTHOUSE}”`);
    await press("Remove");
    const question = within(screen.getByRole("dialog"));
    await settled(() => fireEvent.click(question.getByRole("button", { name: "Remove" })));
    expect(heading(LIGHTHOUSE)).toBeNull();
    // Nothing else was ever opened, so the page asks again.
    expect(heading("What would you like to hear?")).toBeTruthy();
    expect(screen.getByText("What you are listening to will play here.")).toBeTruthy();
  });

  test("that failed is removed after the question too", async () => {
    await startDesk({ fake: "desk-errors" });
    const scan = screen.getByText("Scan0003").closest("li");
    if (scan === null) throw new Error("it is not in the list");
    await settled(() => fireEvent.click(within(scan).getByRole("button", { name: "Remove" })));
    const question = within(screen.getByRole("dialog", { name: /Scan0003/ }));
    await settled(() => fireEvent.click(question.getByRole("button", { name: "Remove" })));
    expect(screen.queryByText("Scan0003")).toBeNull();
  });
});
