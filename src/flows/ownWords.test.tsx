// @vitest-environment happy-dom
import { fireEvent, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { OwnWord, OwnWords, Problem } from "../backend/types";
import { observable } from "../backend/observable";
import { press, pressKey, said, setUpWindow, settled, startApp } from "./startApp";

setUpWindow();

const refused = (kind: Problem["kind"]): Problem => ({ kind, detail: "made up" });

/** Settings, on a list of which the test sees what is asked. */
async function settings(list: OwnWord[] = [], options: Parameters<typeof startApp>[0] = {}) {
  const words = observable<OwnWord[]>(list);
  const ownWords = {
    state: async () => words.get(),
    onChange: words.onChange,
    set: vi.fn<OwnWords["set"]>(async (own, before) =>
      words.set([...words.get().filter(({ word }) => word !== own.word && word !== before), own]),
    ),
    forget: vi.fn<OwnWords["forget"]>(async (word) =>
      words.set(words.get().filter((own) => own.word !== word)),
    ),
    hear: vi.fn<OwnWords["hear"]>(async () => undefined),
  };
  const app = startApp({ fake: "desk", at: "/settings", ownWords, ...options });
  await screen.findByRole("heading", { name: "How words are said" });
  return { ...app, ownWords };
}

const part = () => within(screen.getByRole("region", { name: "How words are said" }));
const field = (name: string) => part().getByRole<HTMLInputElement>("textbox", { name });
const type = (name: string, value: string) =>
  settled(() => fireEvent.change(field(name), { target: { value } }));
const focused = () => document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.textContent;

const NGUYEN = { word: "Nguyen", said: "win" };
const SAOIRSE = { word: "Saoirse", said: "SUR-sha" };

test("a word is written down as it sounds, heard, and kept", async () => {
  const app = await settings();
  expect(part().queryByRole("list")).toBeNull();
  await press("Add a word");
  expect(document.activeElement).toBe(field("Word or name"));
  await type("Word or name", " Nguyen ");
  await type("Said like", "win");
  await press("Hear it");
  expect(app.ownWords.hear).toHaveBeenCalledExactlyOnceWith("win");
  expect(app.ownWords.set, "nothing is kept by hearing it").not.toHaveBeenCalled();
  await app.sample("win");
  await press("Stop");
  expect(app.backend.stopSample).toHaveBeenCalled();
  await app.sample(null);
  await press("Save");
  expect(app.ownWords.set).toHaveBeenCalledExactlyOnceWith(NGUYEN, undefined);
  expect(part().getByRole("list").textContent).toContain("Nguyen “win”");
  expect(part().queryByRole("textbox")).toBeNull();
  expect(focused(), "ready for the next one").toBe("Add a word");
  expect(said()).toContain("Nguyen is said “win” from now on.");
});

test("the word that was kept is on the page, wherever the form had moved it", async () => {
  await settings();
  await press("Add a word");
  await type("Word or name", "Nguyen");
  await type("Said like", "win");
  const shown = vi.spyOn(Element.prototype, "scrollIntoView");
  await press("Save");
  const [row] = shown.mock.contexts as Element[];
  expect(row?.textContent).toContain("Nguyen “win”");
});

test("Enter keeps it, and Escape leaves the form and not the settings", async () => {
  const app = await settings();
  await press("Add a word");
  await type("Word or name", "Nguyen");
  await pressKey("Escape");
  expect(app.path()).toBe("/settings");
  expect(part().queryByRole("textbox")).toBeNull();
  expect(focused()).toBe("Add a word");
  await press("Add a word");
  expect(field("Word or name").value, "what was left is gone").toBe("");
  await type("Word or name", "Nguyen");
  await type("Said like", "win");
  await settled(() => fireEvent.submit(field("Said like")));
  expect(app.ownWords.set).toHaveBeenCalledOnce();
});

test("one in the list can be heard, changed in its place, and removed", async () => {
  const app = await settings([NGUYEN, SAOIRSE]);
  await press("Hear how Saoirse is said");
  expect(app.ownWords.hear).toHaveBeenCalledExactlyOnceWith("SUR-sha");
  await app.sample("SUR-sha");
  await press("Stop saying Saoirse");
  expect(app.backend.stopSample).toHaveBeenCalled();

  await press("Change Saoirse");
  expect(field("Word or name").value).toBe("Saoirse");
  await type("Word or name", "Saorse");
  await type("Said like", "SEER-sha");
  await press("Save");
  expect(app.ownWords.set).toHaveBeenCalledExactlyOnceWith(
    { word: "Saorse", said: "SEER-sha" },
    "Saoirse",
  );
  expect(focused()).toBe("Change Saorse");

  await press("Remove Nguyen");
  expect(app.ownWords.forget).toHaveBeenCalledExactlyOnceWith("Nguyen");
  expect(focused(), "it stays on what comes next").toBe("Change Saorse");
  expect(said()).toContain("Removed: Nguyen");
  await press("Remove Saorse");
  expect(focused()).toBe("Add a word");
});

test("what cannot be said is refused under its field, and what was typed stays", async () => {
  const app = await settings();
  await press("Add a word");
  app.ownWords.set.mockRejectedValueOnce(refused("no-word"));
  await press("Save");
  expect((await screen.findByRole("alert")).textContent).toBe("Write the word or the name first.");
  expect(document.activeElement).toBe(field("Word or name"));
  await type("Word or name", "Nguyen");
  expect(screen.queryByRole("alert")).toBeNull();

  await type("Said like", "ŋwiən");
  app.ownWords.set.mockRejectedValueOnce(refused("no-spelling"));
  await press("Save");
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toBe("Write how it sounds with the letters a to z, such as “win”.");
  expect(document.activeElement).toBe(field("Said like"));
  expect(field("Said like").value).toBe("ŋwiən");
  expect(field("Said like").getAttribute("aria-invalid")).toBe("true");
});

test("why it could not be heard or kept is said where it was asked for", async () => {
  const app = await settings([NGUYEN]);
  app.ownWords.hear.mockRejectedValueOnce(refused("no-speakers"));
  await press("Hear how Nguyen is said");
  expect(await screen.findByText("No speakers or headphones were found.")).toBeTruthy();
  await press("Add a word");
  await type("Word or name", "Ruth");
  expect(screen.queryByText("No speakers or headphones were found.")).toBeNull();
  app.ownWords.set.mockRejectedValueOnce(refused("other"));
  await press("Save");
  expect(part().getByText("Something went wrong.")).toBeTruthy();
});

test("a capital is said to count, where there is one", async () => {
  await settings();
  await press("Add a word");
  const note = "With a capital it counts only where it is written with one.";
  await type("Word or name", "gif");
  expect(screen.queryByText(note)).toBeNull();
  await type("Word or name", "Reading");
  expect(screen.getByText(note)).toBeTruthy();
});

test("before the voices are there a word can be kept and not heard", async () => {
  const app = await settings([NGUYEN], {
    setup: { state: "downloading", doneBytes: 1, totalBytes: 2 },
  });
  expect(part().getByText("It can be heard once the voices are ready.")).toBeTruthy();
  await press("Hear how Nguyen is said");
  expect(app.ownWords.hear).not.toHaveBeenCalled();
});

test("on a phone there is no such list", async () => {
  startApp({ fake: "phone,ready", at: "/settings" });
  await screen.findByRole("heading", { name: "Settings" });
  expect(screen.queryByRole("heading", { name: "How words are said" })).toBeNull();
});
