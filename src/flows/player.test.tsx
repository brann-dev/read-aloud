// @vitest-environment happy-dom
import { fireEvent, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";

import type { Backend, Playback } from "../backend/types";
import {
  makeNarrow,
  place,
  press,
  pressKey,
  sentence,
  settled,
  setUpWindow,
  spoken,
  startApp,
  status,
} from "./startApp";

setUpWindow();

const TEXT = "The Notebook\n\nOne is here. Two is here.\n\nThree is here.";

/** A text of four sentences, the title among them, is open and nothing has been heard yet. */
async function startText(options: Parameters<typeof startApp>[0] = {}) {
  const app = startApp(options);
  await press(/^Paste text/);
  await settled(() => fireEvent.change(screen.getByLabelText("Text"), { target: { value: TEXT } }));
  const sheet = within(screen.getByRole("dialog"));
  await settled(() => fireEvent.click(sheet.getByRole("button", { name: "Add" })));
  await screen.findByRole("heading", { name: "The Notebook" });
  return app;
}

describe("the voice in the text", () => {
  test("marks the sentence and the word being spoken", async () => {
    const app = await startText();
    expect(sentence("The Notebook").getAttribute("aria-current")).toBe("true");
    await app.playback({ state: "playing", ...spoken(1) });
    const one = sentence("One is here.");
    expect(one.getAttribute("aria-current")).toBe("true");
    expect(one.querySelector("[data-word]")?.textContent).toBe("One");
    expect(document.querySelectorAll("[data-sentence][aria-current]")).toHaveLength(1);
  });

  test("reads from a sentence that is pressed, and steps from where it was asked to go", async () => {
    const app = await startText();
    const forward = screen.getByRole("button", { name: "Skip a sentence" });
    // Quicker than the backend can say where it is.
    await settled(() => {
      fireEvent.click(sentence("One is here."));
      fireEvent.click(forward);
      fireEvent.click(forward);
    });
    expect(vi.mocked(app.backend.play).mock.calls).toEqual([[place(1)], [place(2)], [place(3)]]);
    await app.playback({ state: "preparing", ...place(3) });
    expect(status()).toBe("Getting ready…");
  });

  test("steps on from the backend's last word, drawn or not", async () => {
    const app = await startText();
    const forward = screen.getByRole("button", { name: "Skip a sentence" });
    await settled(() => {
      fireEvent.click(forward);
      app.tellPlayback({ state: "preparing", ...place(1) });
      fireEvent.click(forward);
    });
    expect(vi.mocked(app.backend.play).mock.calls).toEqual([[place(1)], [place(2)]]);
  });

  test("has one tab stop in the text", async () => {
    const app = await startText();
    await app.playback({ state: "playing", ...spoken(2) });
    const stops = [...document.querySelectorAll('[data-sentence][tabindex="0"]')];
    expect(stops).toEqual([sentence("Two is here.")]);
  });

  test("a text called by its first words does not repeat them as a title above it", async () => {
    startApp();
    await press(/^Paste text/);
    const text = { target: { value: "One is here. Two is here." } };
    await settled(() => fireEvent.change(screen.getByLabelText("Text"), text));
    const sheet = within(screen.getByRole("dialog"));
    await settled(() => fireEvent.click(sheet.getByRole("button", { name: "Add" })));
    const title = screen.getByRole("heading", { level: 1 });
    expect(title.textContent).toBe("One is here. Two is here");
    expect(title.className).toBe("for-screen-readers");
  });
});

describe("the player", () => {
  test("a screen reader is told what changes, and never the text", async () => {
    const app = await startText();
    expect(status()).toBe("Ready to play");
    await app.playback({ state: "preparing", ...place(0) });
    expect(status()).toBe("Getting ready…");
    await app.playback({ state: "playing", ...spoken(0) });
    expect(status()).toBe("Playing");
    await app.playback({ state: "preparing", ...place(1) });
    expect(status()).toBe("Catching up…");
    await app.playback({ state: "playing", ...spoken(1) });
    await app.playback({ state: "paused", ...spoken(1) });
    expect(status()).toBe("Paused");
    await app.playback({ state: "finished" });
    expect(status()).toBe("The end.");
  });

  test("offers another try at the sentence that failed", async () => {
    const app = await startText();
    const problem = { kind: "no-speakers", detail: "ALSA lib pcm.c" } as const;
    await app.playback({ state: "failed", ...place(2), problem });
    expect(screen.getAllByText("No speakers or headphones were found.")).not.toHaveLength(0);
    expect(screen.queryByText("ALSA lib pcm.c")).toBeNull();
    await press("Try again");
    expect(app.backend.play).toHaveBeenLastCalledWith(place(2));
  });

  test("a command that is refused is shown like any other failure", async () => {
    await startText({
      play: async () => {
        throw new Error("no such command");
      },
    });
    await press("Play");
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
    expect(screen.getByText("no such command").closest("details")).not.toBeNull();
  });

  test("at the end it can be heard again, from the text and from the player", async () => {
    const app = await startText();
    await app.playback({ state: "finished" });
    expect(screen.getByRole("heading", { name: "The end." })).toBeTruthy();
    expect(screen.queryByText(/ left$/)).toBeNull();
    // The voice can still be changed there.
    expect(screen.getByRole("button", { name: "Heart Voice" })).toBeTruthy();
    const again = screen.getAllByRole("button", { name: "Listen again" });
    expect(again).toHaveLength(2);
    for (const button of again) {
      await settled(() => fireEvent.click(button));
      expect(app.backend.play).toHaveBeenLastCalledWith(place(0));
      await app.playback({ state: "finished" });
    }
  });

  test("at the end the next one that has not been heard is offered", async () => {
    const app = startApp({ fake: "desk" });
    await press("Play");
    await app.playback({ state: "finished" });
    const next = within(screen.getByRole("region", { name: "Next in the library" }));
    expect(next.getByRole("heading", { name: "How to Sharpen a Chef’s Knife" })).toBeTruthy();
    await settled(() => fireEvent.click(next.getByRole("link", { name: "Listen to this" })));
    expect(app.path()).toBe("/read/4");
    expect(app.backend.open).toHaveBeenLastCalledWith(4);
    expect(app.backend.play).toHaveBeenLastCalledWith(undefined);
  });
});

describe("the keys", () => {
  test("move the voice, wherever the focus is", async () => {
    const app = await startText();
    await app.playback({ state: "playing", ...spoken(1) });
    (document.activeElement as HTMLElement).blur();
    await pressKey(" ");
    expect(app.backend.pause).toHaveBeenCalledOnce();
    await pressKey("ArrowRight");
    expect(app.backend.play).toHaveBeenLastCalledWith(place(2));
    await pressKey("ArrowLeft");
    expect(app.backend.play).toHaveBeenLastCalledWith(place(1));
    await pressKey("ArrowRight", { shiftKey: true });
    expect(app.backend.play).toHaveBeenLastCalledWith(place(3));
  });

  test("change the text size with Ctrl or Cmd, and it is kept for the next time", async () => {
    await startText();
    await pressKey("+", { ctrlKey: true });
    await pressKey("=", { metaKey: true });
    await pressKey("-", { ctrlKey: true });
    expect(document.querySelector("article")?.dataset["size"]).toBe("large");
    expect(localStorage.getItem("read-aloud.text-size")).toBe("large");
  });

  test("Escape goes to the library: to its entry, or in a narrow window to its screen", async () => {
    const app = startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "Play" });
    await pressKey("Escape");
    expect(document.activeElement?.textContent).toMatch(/^The Lighthouse Keeper’s Notebook/);
    expect(app.path()).toBe("/read/5");
    makeNarrow(true);
    await pressKey("Escape");
    expect(app.path()).toBe("/library");
  });
});

describe("the voice", () => {
  test("is chosen from a list, and the button names it", async () => {
    const app = await startText();
    const button = screen.getByRole("button", { name: "Heart Voice" });
    await press("Heart Voice");
    const list = within(screen.getByRole("dialog", { name: "Voice" }));
    expect(document.activeElement).toBe(list.getByRole("radio", { name: /Heart/ }));
    await settled(() => fireEvent.click(list.getByRole("radio", { name: /George.*British man/ })));
    expect(app.backend.setVoice).toHaveBeenCalledWith("bm_george");
    expect(button.textContent).toBe("George Voice");
    await pressKey("Escape");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("heading", { name: "The Notebook" })).toBeTruthy();
    expect(document.activeElement).toBe(button);
  });

  test.each<[string, Playback]>([
    ["before anything was read", { state: "idle", ...place(0) }],
    ["while it is paused", { state: "paused", ...spoken(1) }],
    ["after the end", { state: "finished" }],
  ])("chosen %s is heard at once", async (_case, playback) => {
    const app = await startText();
    await app.playback(playback);
    await press("Heart Voice");
    expect(screen.getByText("Choose one to hear it.")).toBeTruthy();
    await press(/George/, "radio");
    // From where it stood: the backend knows the place, and starts again after the end.
    expect(app.backend.play).toHaveBeenCalledExactlyOnceWith();
    expect(app.backend.setVoice).toHaveBeenCalledWith("bm_george");
  });

  test("chosen while it reads is left to the backend, which says the sentence again", async () => {
    const app = await startText();
    await app.playback({ state: "playing", ...spoken(1) });
    await press("Heart Voice");
    expect(screen.getByText("Reading now")).toBeTruthy();
    await press(/George/, "radio");
    expect(app.backend.setVoice).toHaveBeenCalledWith("bm_george");
    expect(app.backend.play).not.toHaveBeenCalled();
  });

  test.each([
    ["refused: the one before is still in use", "af_heart", "Heart Voice"],
    ["in use but not saved for the next start", "bm_george", "George Voice"],
  ])("that is %s", async (_case, inUse, named) => {
    const voice = vi.fn<Backend["voice"]>(async () => inUse).mockResolvedValueOnce("af_heart");
    await startText({
      voice,
      setVoice: async () => {
        throw new Error("the disk is full");
      },
    });
    const button = screen.getByRole("button", { name: "Heart Voice" });
    await press("Heart Voice");
    await press(/George/, "radio");
    expect(screen.getByText("the disk is full")).toBeTruthy();
    expect(button.textContent).toBe(named);
    expect(voice).toHaveBeenCalledTimes(2);
  });
});

afterEach(() => vi.restoreAllMocks());
