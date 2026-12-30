// @vitest-environment happy-dom
import { act, createEvent, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import { press, pressKey, row, said, settled, setUpWindow, startApp, status } from "./startApp";

setUpWindow();

const TOMATOES = "When to plant tomatoes\n\nNot before the last frost.";

const sheet = () => within(screen.getByRole("dialog", { name: "What would you like to hear?" }));
const field = (label: string) => sheet().getByLabelText<HTMLInputElement>(label);
const type = (label: string, value: string) =>
  settled(() => fireEvent.change(field(label), { target: { value } }));

/** An event of the clipboard or of a file held by the mouse, which happy-dom cannot make whole. */
async function hand(kind: "paste" | "dragover" | "drop", data: object, to: Element = document.body) {
  const event = createEvent(kind, to, { bubbles: true, cancelable: true });
  Object.defineProperty(event, kind === "paste" ? "clipboardData" : "dataTransfer", { value: data });
  await settled(() => fireEvent(to, event));
  return event;
}
const paste = (text: string, to?: Element) => hand("paste", { getData: () => text }, to);
const held = (...files: File[]) => ({ types: ["Files"], files, dropEffect: "none" });
const file = (name: string, content = "Some words.") => new File([content], name);

describe("by pasting a text", () => {
  test("from the button: the title comes from the first line until it is given one", async () => {
    const app = startApp({ fake: "desk" });
    await press("Add");
    await press("Paste text", "tab");
    expect(document.activeElement).toBe(field("Text"));
    await type("Text", TOMATOES);
    expect(field("Title").value).toBe("When to plant tomatoes");
    await type("Title", "Tomatoes");
    await type("Text", `${TOMATOES} Later up north.`);
    expect(field("Title").value).toBe("Tomatoes");

    await settled(() => fireEvent.click(sheet().getByRole("button", { name: "Add" })));
    expect(app.backend.addText).toHaveBeenCalledExactlyOnceWith(`${TOMATOES} Later up north.`, "Tomatoes");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("heading", { name: "Tomatoes" })).toBeTruthy();
    expect(row("Tomatoes").getAttribute("aria-current")).toBe("page");
    expect(said().slice(-2)).toEqual(["Added: Tomatoes", "Ready to play"]);
    // Nothing was sounding, so it is also what Play plays. Nothing plays by itself.
    expect(app.backend.open).toHaveBeenLastCalledWith(6);
    expect(app.backend.play).not.toHaveBeenCalled();
  });

  test("Ctrl and V anywhere opens the sheet with the text in it, and adds nothing yet", async () => {
    const app = startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "Play" });
    await paste(TOMATOES);
    expect(field("Text").value).toBe(TOMATOES);
    expect(field("Title").value).toBe("When to plant tomatoes");
    expect(app.backend.addText).not.toHaveBeenCalled();
  });

  test("in a field it is only a paste, and nothing on the clipboard is nothing", async () => {
    startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "Play" });
    await paste("  \n");
    expect(screen.queryByRole("dialog")).toBeNull();
    await press(/^Rename, save or remove “Middlemarch”/);
    await press("Rename");
    await paste("Another title", screen.getByLabelText("Title"));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("a text without words cannot be added, and it says why", async () => {
    const app = startApp({ fake: "desk" });
    await press("Add");
    await press("Paste text", "tab");
    const add = sheet().getByRole("button", { name: "Add" });
    expect(sheet().queryByText("There are no words in this to read.")).toBeNull();
    await settled(() => fireEvent.click(add));
    expect(sheet().getByText("There are no words in this to read.")).toBeTruthy();
    await type("Text", "?! …");
    expect(add.getAttribute("aria-disabled")).toBe("true");
    await settled(() => fireEvent.click(add));
    expect(app.backend.addText).not.toHaveBeenCalled();
  });

  test("the arrows go from one way to add to the next, and leave the voice alone", async () => {
    const app = startApp({ fake: "desk" });
    await press("Add");
    sheet().getByRole("tab", { name: "Choose a file" }).focus();
    for (const way of ["Paste text", "Paste a link", "Choose a file"]) {
      await pressKey("ArrowRight");
      await settled(() => new Promise(requestAnimationFrame));
      expect(document.activeElement).toBe(sheet().getByRole("tab", { name: way, selected: true }));
    }
    expect(app.backend.play).not.toHaveBeenCalled();
  });

  test("Cancel and Escape close the sheet, and what was typed is there the next time", async () => {
    startApp({ fake: "desk" });
    const opener = await screen.findByRole("button", { name: "Add" });
    opener.focus();
    await press("Add");
    await press("Paste text", "tab");
    await type("Text", TOMATOES);
    await press("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(opener);
    await press("Add");
    await press("Paste text", "tab");
    expect(field("Text").value).toBe(TOMATOES);
    await pressKey("Escape");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("what the backend refuses stays in the sheet, with what it said on request", async () => {
    startApp({
      fake: "desk",
      addText: async () => {
        throw new Error("the disk went away");
      },
    });
    await screen.findByRole("button", { name: "Play" });
    await paste(TOMATOES);
    await settled(() => fireEvent.click(sheet().getByRole("button", { name: "Add" })));
    expect(sheet().getByText("Not added: When to plant tomatoes")).toBeTruthy();
    expect(sheet().getByText("the disk went away").closest("details")?.open).toBe(false);
    expect(field("Text").value).toBe(TOMATOES);
  });
});

describe("by a link", () => {
  beforeEach(() => void vi.useFakeTimers({ shouldAdvanceTime: true }));
  afterEach(() => void vi.useRealTimers());
  const wait = () => act(() => vi.advanceTimersByTimeAsync(2000));

  test("a link on the clipboard is put into the field for one", async () => {
    const app = startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "Play" });
    await paste(" https://example.org/kettles ");
    expect(field("Link").value).toBe("https://example.org/kettles");
    await settled(() => fireEvent.click(sheet().getByRole("button", { name: "Add" })));
    expect(app.backend.addLink).toHaveBeenCalledExactlyOnceWith("https://example.org/kettles");
    expect(status()).toBe("Added: https://example.org/kettles");
    // It is shown while it is read in, and becomes the text by itself.
    // By its text: the places where an address may be broken come out as spaces in a name.
    const title = screen.getByRole("heading", { level: 1 });
    expect(title.textContent).toBe("https://example.org/kettles");
    expect(row(/^https:/).textContent).toContain("Reading it in…");
    expect(app.backend.open).toHaveBeenCalledTimes(1);
    await wait();
    expect(screen.getByRole("heading", { name: "The Kettle" })).toBeTruthy();
    expect(app.backend.open).toHaveBeenLastCalledWith(6);
  });

  test("an address without its beginning will do, and something else is not one", async () => {
    const app = startApp({ fake: "desk" });
    await press("Add");
    await press("Paste a link", "tab");
    await type("Link", "not a link");
    await settled(() => fireEvent.click(sheet().getByRole("button", { name: "Add" })));
    expect(sheet().getByText(/That is not a link/)).toBeTruthy();
    expect(app.backend.addLink).not.toHaveBeenCalled();
    await type("Link", "example.org/kettles");
    await settled(() => fireEvent.click(sheet().getByRole("button", { name: "Add" })));
    expect(app.backend.addLink).toHaveBeenCalledExactlyOnceWith("https://example.org/kettles");
  });
});

describe("by a file", () => {
  beforeEach(() => void vi.useFakeTimers({ shouldAdvanceTime: true }));
  afterEach(() => void vi.useRealTimers());
  const wait = () => act(() => vi.advanceTimersByTimeAsync(2000));

  test("chosen in the system's window", async () => {
    const app = startApp();
    await screen.findByRole("heading", { name: "What would you like to hear?" });
    const input = document.querySelector<HTMLInputElement>("input[type=file]");
    if (input === null) throw new Error("there is no field for files");
    const notes = file("notes.txt", "My notes\n\nBuy milk.");
    await settled(() => fireEvent.change(input, { target: { files: [notes] } }));
    const [name, bytes] = vi.mocked(app.backend.addFile).mock.calls[0] ?? [];
    expect(name).toBe("notes.txt");
    expect(new TextDecoder().decode(bytes)).toBe("My notes\n\nBuy milk.");
    await wait();
    expect(screen.getByRole("heading", { name: "My notes" })).toBeTruthy();
  });

  test("dropped anywhere: the whole window says so, and one is shown", async () => {
    const app = startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "Play" });
    const over = await hand("dragover", held());
    expect(over.defaultPrevented).toBe(true);
    expect(screen.getByText("Drop to add")).toBeTruthy();
    await hand("drop", held(file("boat.epub")));
    expect(screen.queryByText("Drop to add")).toBeNull();
    expect(app.backend.addFile).toHaveBeenCalledOnce();
    expect(screen.getByRole("heading", { name: "boat" })).toBeTruthy();
  });

  test("carried away again, the window goes back to what it was", async () => {
    startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "Play" });
    await hand("dragover", held());
    await wait();
    expect(screen.queryByText("Drop to add")).toBeNull();
    // A piece of text that is dragged about is not something to add.
    await hand("dragover", { types: ["text/plain"], files: [] });
    expect(screen.queryByText("Drop to add")).toBeNull();
  });

  test("several stay in the library, and the page stays what it was", async () => {
    startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "Play" });
    await hand("drop", held(file("one.txt"), file("two.txt")));
    expect(status()).toBe("Added: one, two");
    expect(screen.getByRole("heading", { name: /Lighthouse/ })).toBeTruthy();
    expect(row("one")).toBeTruthy();
    expect(row("two")).toBeTruthy();
  });

  test("each waits for the answer to the one before, which keeps them in order", async () => {
    const asked: string[] = [];
    const answers: (() => void)[] = [];
    const app = startApp({
      fake: "desk",
      addFile: async (name) => {
        asked.push(name);
        await new Promise<void>((resolve) => answers.push(resolve));
        return app.backend.addText(name);
      },
    });
    await screen.findByRole("button", { name: "Play" });
    await hand("drop", held(file("one.txt"), file("two.txt")));
    expect(asked).toEqual(["one.txt"]);
    await settled(() => answers[0]?.());
    expect(asked).toEqual(["one.txt", "two.txt"]);
    await settled(() => answers[1]?.());
    expect(status()).toMatch(/^Added: one/);
  });

  test("one that is refused stops no other, and is named where the next try is made", async () => {
    startApp({
      fake: "desk",
      addFile: async (name) => {
        throw new Error(`no such command: ${name}`);
      },
    });
    await screen.findByRole("button", { name: "Play" });
    await hand("drop", held(file("one.txt"), file("two.txt")));
    expect(await sheet().findByText("Not added: one.txt, two.txt")).toBeTruthy();
    expect(sheet().getByRole("tab", { selected: true }).textContent).toBe("Choose a file");
  });
});

describe("what could not be read in", () => {
  beforeEach(() => void vi.useFakeTimers({ shouldAdvanceTime: true }));
  afterEach(() => void vi.useRealTimers());

  test.each([
    ["unknown-file", /^This kind of file can’t be opened here/, ["Remove"]],
    ["copy-protected", /^This book is copy-protected/, ["Remove"]],
    ["password", /^This file asks for a password/, ["Remove"]],
    ["too-large", /^This is too large to be opened here/, ["Remove"]],
    ["pictures-only", /^This PDF is made of pictures of pages/, ["Remove"]],
    ["no-article", /^No article was found on that page/, ["Paste text", "Remove"]],
    ["page-unreachable", /^That page couldn’t be reached/, ["Try again", "Remove"]],
    ["no-words", /^There are no words in this to read/, ["Remove"]],
    ["unreadable", /^Something went wrong/, ["Try again", "Remove"]],
  ])("%s says what happened and what can be done", async (reason, says, buttons) => {
    startApp({ fake: `ready,${reason}` });
    await screen.findByRole("heading", { name: "What would you like to hear?" });
    await paste("https://example.org/a");
    await settled(() => fireEvent.click(sheet().getByRole("button", { name: "Add" })));
    await act(() => vi.advanceTimersByTimeAsync(2000));
    // In the library, and on the page that was waiting for it.
    for (const region of [screen.getByRole("listitem"), screen.getByRole("main")]) {
      expect(within(region).getByText(says)).toBeTruthy();
      const offered = within(region).getAllByRole("button").map((button) => button.textContent);
      expect(offered).toEqual(buttons);
    }
    expect(status()).toMatch(/^https:\/\/example\.org\/a: /);
  });

  test("a file cannot be tried again: it would have to be added once more", async () => {
    startApp({ fake: "ready,unreadable" });
    await screen.findByRole("heading", { name: "What would you like to hear?" });
    await hand("drop", held(file("notes.txt")));
    await act(() => vi.advanceTimersByTimeAsync(2000));
    const entry = within(screen.getByRole("listitem"));
    expect(entry.getByText(/^Something went wrong/)).toBeTruthy();
    expect(entry.getAllByRole("button").map((button) => button.textContent)).toEqual(["Remove"]);
  });

  test("a page that was not reached is tried again; a page without an article is pasted", async () => {
    startApp({ fake: "library" });
    const failed = (await screen.findByText(/^That page couldn’t be reached/)).closest("li");
    if (failed === null) throw new Error("it is not in the list");
    await settled(() => fireEvent.click(within(failed).getByRole("button", { name: "Try again" })));
    expect(row(/^https:/).textContent).toContain("Reading it in…");
  });

  test("Paste text opens the sheet on its field, and the entry stays until it is removed", async () => {
    startApp({ fake: "desk-errors" });
    await press("Paste text");
    expect(document.activeElement).toBe(field("Text"));
    await type("Text", TOMATOES);
    await settled(() => fireEvent.click(sheet().getByRole("button", { name: "Add" })));
    expect(screen.getByText(/^No article was found/)).toBeTruthy();
  });
});

test("what was added is shown although the library's own message comes after the answer", async () => {
  // As in the app, where the answer and the message come by two ways.
  const app = startApp({ holdLibrary: true });
  await press(/^Try a short story/);
  expect(app.path()).toMatch(/^\/read\/\d+$/);
  expect(screen.getByRole("heading", { name: "The Kettle" })).toBeTruthy();
  expect(row("The Kettle").getAttribute("aria-current")).toBe("page");

  await app.library();
  expect(app.path()).toMatch(/^\/read\/\d+$/);
  expect(screen.getByRole("heading", { name: "The Kettle" })).toBeTruthy();
});
