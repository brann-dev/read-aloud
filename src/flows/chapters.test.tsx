// @vitest-environment happy-dom
import { act, fireEvent, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import {
  place,
  press,
  pressKey,
  sentence,
  settled,
  setUpWindow,
  spoken,
  startApp,
} from "./startApp";

setUpWindow();

/** "The Lighthouse": The Tower, The Stairs, where the listener is, and The Notebook. */
async function startBook() {
  const app = startApp({ fake: "library" });
  await screen.findByRole("heading", { name: "The Lighthouse" });
  const [entry] = (await app.backend.library()).entries;
  /** The voice goes to a place, as the backend tells of it. */
  const voiceAt = async (sentence: number, chapter: number) => {
    await app.reading({ id: entry?.id ?? 0, title: "The Lighthouse", chapter });
    await app.playback({ state: "playing", ...spoken(sentence, chapter) });
  };
  return { ...app, voiceAt };
}

const chapter = (name: string) => screen.queryByRole("heading", { level: 2, name });

test("a book shows the chapter the listener is at, with its title and its place in the book", async () => {
  await startBook();
  expect(chapter("The Stairs")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Chapter 2 of 3" })).toBeTruthy();
  expect(screen.getByRole("link", { name: "The Lighthouse, Chapter 2 of 3. Show the text" })).toBeTruthy();
});

test("a chapter whose title is also read has it once, and it is marked when it is spoken", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const app = startApp();
  await screen.findByRole("heading", { name: "What would you like to hear?" });
  await settled(() => app.backend.addFile("tower.epub", new Uint8Array([1])));
  await act(() => vi.advanceTimersByTimeAsync(2000));
  vi.useRealTimers();
  await press(/^tower/, "link");
  const title = screen.getByRole("heading", { level: 2, name: "The Tower" });
  expect(screen.getAllByText("The Tower", { selector: "main *" })).toHaveLength(1);
  expect(within(title).getByRole("button").getAttribute("aria-current")).toBe("true");
});

test("the one before and the next are turned to, and the voice stays where it is", async () => {
  const app = await startBook();
  await app.voiceAt(2, 1);
  await press("Previous chapter");
  expect(chapter("The Tower")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Previous chapter" }).getAttribute("aria-disabled")).toBe(
    "true",
  );
  expect(document.querySelectorAll("[data-sentence][aria-current]")).toHaveLength(0);
  expect(app.backend.play).not.toHaveBeenCalled();

  await press("Back to where it’s reading");
  expect(chapter("The Stairs")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Back to where it’s reading" })).toBeNull();
  // The button that is gone has not taken the keyboard with it.
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Pause" }));
});

test("the list names them all, and shows the one that is chosen", async () => {
  const app = await startBook();
  await press("Chapter 2 of 3");
  const list = within(screen.getByRole("dialog", { name: "Chapters" }));
  expect(document.activeElement).toBe(list.getByRole("button", { name: /The Stairs/ }));
  await settled(() => fireEvent.click(list.getByRole("button", { name: /The Notebook/ })));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(chapter("The Notebook")).toBeTruthy();
  await press("Listen to this chapter");
  expect(app.backend.play).toHaveBeenCalledExactlyOnceWith(place(0, 2));
});

test("the text goes on with the voice into the next chapter", async () => {
  const app = await startBook();
  await app.voiceAt(3, 1);
  await app.voiceAt(0, 2);
  expect(chapter("The Notebook")).toBeTruthy();
  expect(sentence("She wrote down the wind.").getAttribute("aria-current")).toBe("true");
});

test("the text stays with somebody who has turned to another chapter", async () => {
  const app = await startBook();
  await app.voiceAt(3, 1);
  await press("Previous chapter");
  await app.voiceAt(0, 2);
  expect(chapter("The Tower")).toBeTruthy();
});

test("the steps lead from one chapter into the other", async () => {
  const app = await startBook();
  await app.voiceAt(3, 1);
  await press("Skip a sentence");
  expect(app.backend.play).toHaveBeenLastCalledWith(place(0, 2));
  await app.voiceAt(0, 2);
  await app.voiceAt(0, 1);
  await press("Back a sentence");
  expect(app.backend.play).toHaveBeenLastCalledWith(place(3, 0));
  await app.voiceAt(3, 0);
  await app.voiceAt(0, 1);
  await pressKey("ArrowLeft", { shiftKey: true });
  // The last paragraph of the chapter before.
  expect(app.backend.play).toHaveBeenLastCalledWith(place(2, 0));
});

test("a press on the progress line reads from there, in whatever chapter that is", async () => {
  const app = await startBook();
  await app.voiceAt(0, 1);
  const strip = document.querySelector("section [aria-hidden=true]:has(> i)");
  if (strip === null) throw new Error("there is no progress line with marks");
  strip.getBoundingClientRect = () => new DOMRect(0, 0, 1000, 20);
  strip.setPointerCapture = () => undefined;
  const at = async (clientX: number) => {
    await settled(() => fireEvent.pointerDown(strip, { clientX, button: 0 }));
    await settled(() => fireEvent.pointerUp(strip, { clientX }));
  };
  await at(0);
  expect(app.backend.play).toHaveBeenLastCalledWith(place(0, 0));
  await at(999);
  expect(app.backend.play).toHaveBeenLastCalledWith(place(2, 2));
});

test("at the end of a chapter the next one is offered, and at the end of the book the end", async () => {
  const app = await startBook();
  await press(/^Next chapter\s*The Notebook/);
  expect(chapter("The Notebook")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Next chapter\s*The/ })).toBeNull();
  await app.voiceAt(2, 2);
  await app.playback({ state: "finished" });
  expect(screen.getByRole("heading", { name: "The end." })).toBeTruthy();
});
