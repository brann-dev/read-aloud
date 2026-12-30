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

  test("headings are headings, and read like any other sentence", async () => {
    const app = startApp({ fake: "desk", at: "/read/4" });
    const heading = await screen.findByRole("heading", { level: 2, name: "On the stone" });
    // The first of them is the title, and is there once.
    expect(screen.getAllByText("How to Sharpen a Chef’s Knife", { selector: "main *" })).toHaveLength(1);
    expect(screen.getAllByRole("heading", { level: 2 }).map((one) => one.textContent)).toEqual([
      ...["What you need", "On the stone", "Is it sharp?"],
    ]);
    const spokenHeading = within(heading).getByRole("button", { name: "On the stone" });
    await settled(() => fireEvent.click(spokenHeading));
    const at = Number(spokenHeading.dataset["sentence"]);
    expect(app.backend.play).toHaveBeenCalledExactlyOnceWith(place(at));
    await app.playback({ state: "playing", ...spoken(at) });
    expect(spokenHeading.getAttribute("aria-current")).toBe("true");
    expect(spokenHeading.querySelector("[data-word]")).not.toBeNull();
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

describe("the speed", () => {
  test("is chosen from a list of six, and every time that is shown goes by it", async () => {
    const app = startApp({ fake: "desk" });
    await press("1× Speed");
    const list = within(screen.getByRole("dialog", { name: "Speed" }));
    expect(list.getAllByRole("radio")).toHaveLength(6);
    const row = () => screen.getByRole("link", { name: /^How to Sharpen/ }).textContent;
    expect(row()).toMatch(/11 min/);
    expect(screen.getByText("Pasted text · 6 min")).toBeTruthy();
    await settled(() => fireEvent.click(list.getByRole("radio", { name: "2×" })));
    expect(app.backend.setSpeed).toHaveBeenCalledExactlyOnceWith(2);
    expect(screen.getByRole("button", { name: "2× Speed" })).toBeTruthy();
    expect(row()).toMatch(/6 min/);
    expect(screen.getByText("Pasted text · 3 min")).toBeTruthy();
    expect(screen.getByRole("region", { name: "Player" }).textContent).toMatch(/1:15 · 1 min 46 left/);
  });

  test("goes up and down with the keys, says so, and stops at either end", async () => {
    const app = startApp({ fake: "desk" });
    await screen.findByRole("button", { name: "1× Speed" });
    await pressKey("ArrowUp");
    expect(app.backend.setSpeed).toHaveBeenLastCalledWith(1.2);
    expect(status()).toBe("Speed 1.2×");
    for (const _ of ["1×", "0.8×", "still 0.8×"]) await pressKey("ArrowDown");
    expect(status()).toBe("Speed 0.8×");
    expect(vi.mocked(app.backend.setSpeed).mock.calls).toEqual([[1.2], [1], [0.8]]);
  });

  test("lengths that were measured at the last speed are not counted at the new one", async () => {
    const app = await startText();
    // The title takes a minute, far more than was guessed.
    await app.playback({ state: "playing", ...spoken(0) });
    await app.playback({ state: "paused", ...spoken(1) });
    expect(screen.getByText(/^1:00 · /)).toBeTruthy();
    await pressKey("ArrowUp");
    await app.playback({ state: "paused", ...spoken(1), durationMs: 0, words: [] });
    expect(screen.getByText(/^0:00 · /)).toBeTruthy();
  });

  test("that the backend refuses is taken back", async () => {
    startApp({
      fake: "desk",
      setSpeed: async () => {
        throw new Error("the disk is full");
      },
    });
    await press("1× Speed");
    await press("1.5×", "radio");
    expect(screen.getByText("the disk is full")).toBeTruthy();
    expect(screen.getByRole("button", { name: "1× Speed" })).toBeTruthy();
  });
});

describe("the sleep timer", () => {
  const choice = (name: string | RegExp) => screen.getByRole<HTMLInputElement>("radio", { name });

  test("is set from a list of six, and the button says what is left", async () => {
    const setSleepTimer = vi.fn<Backend["setSleepTimer"]>(async () => undefined);
    const app = startApp({ fake: "library", setSleepTimer });
    await press("Off Sleep timer");
    expect(screen.getAllByRole("radio").map((one) => one.closest("label")?.textContent?.trim())).toEqual([
      ...["Off", "15 minutes", "30 minutes", "45 minutes", "60 minutes", "End of chapter"],
    ]);
    expect(choice("Off").checked).toBe(true);
    await press("30 minutes", "radio");
    expect(setSleepTimer).toHaveBeenLastCalledWith(30);
    await app.sleepTimer({ choice: 30, minutesLeft: 30 });
    expect(choice("30 minutes").checked).toBe(true);
    await app.sleepTimer({ choice: 30, minutesLeft: 25 });
    expect(screen.getByRole("button", { name: "25 min Sleep timer" })).toBeTruthy();
    // The same minutes once more begin anew.
    await press("30 minutes", "radio");
    expect(setSleepTimer).toHaveBeenCalledTimes(2);

    await press("End of chapter", "radio");
    expect(setSleepTimer).toHaveBeenLastCalledWith("end-of-chapter");
    await app.sleepTimer({ choice: "end-of-chapter", minutesLeft: null });
    expect(screen.getByRole("button", { name: "End of chapter Sleep timer" })).toBeTruthy();
  });

  test("is off again when it has run out, and the reading is paused", async () => {
    const app = await startText();
    await app.playback({ state: "playing", ...spoken(1) });
    await app.sleepTimer({ choice: 15, minutesLeft: 1 });
    expect(screen.getByRole("button", { name: "1 min Sleep timer" })).toBeTruthy();
    await app.playback({ state: "paused", ...spoken(2), durationMs: 0, words: [] });
    await app.sleepTimer({ choice: "off", minutesLeft: null });
    expect(screen.getByRole("button", { name: "Off Sleep timer" })).toBeTruthy();
    expect(status()).toBe("Paused");
    expect(sentence("Two is here.").getAttribute("aria-current")).toBe("true");
  });

  test("a text without chapters has no end of one, and it says so", async () => {
    await startText();
    await press("Off Sleep timer");
    expect(choice("End of chapter This one has no chapters").disabled).toBe(true);
  });

  test("one that is refused says why, and stays what it was", async () => {
    await startText({
      setSleepTimer: async () => {
        throw new Error("no such command");
      },
    });
    await press("Off Sleep timer");
    await press("15 minutes", "radio");
    expect(screen.getByText("no such command")).toBeTruthy();
    expect(choice("Off").checked).toBe(true);
  });
});

describe("the voice", () => {
  test("has a sample to play, which another replaces and a second press stops", async () => {
    const app = await startText();
    await press("Heart Voice");
    await press("Play a sample of Emma");
    expect(app.backend.sample).toHaveBeenLastCalledWith("bf_emma");
    // A sample is only to be heard: the voice that reads is still the same.
    expect(app.backend.setVoice).not.toHaveBeenCalled();
    await app.sample("bf_emma");
    expect(screen.getByRole("radio", { name: /^Emma British woman Playing/ })).toBeTruthy();
    await press("Play a sample of George");
    expect(app.backend.sample).toHaveBeenLastCalledWith("bm_george");
    await app.sample("bm_george");
    expect(screen.getByRole("button", { name: "Play a sample of Emma" })).toBeTruthy();
    await press("Stop the sample of George");
    expect(app.backend.stopSample).toHaveBeenCalledOnce();
    await app.sample(null);
    expect(screen.queryByText("Playing", { selector: "label *" })).toBeNull();
  });

  test("the sample ends with the list it was started from", async () => {
    const app = await startText();
    await press("Heart Voice");
    await press("Play a sample of Emma");
    await app.sample("bf_emma");
    await pressKey("Escape");
    expect(app.backend.stopSample).toHaveBeenCalledOnce();
  });

  test("a sample that cannot be heard says why", async () => {
    await startText({
      sample: async () => {
        throw { kind: "no-speakers", detail: "" };
      },
    });
    await press("Heart Voice");
    await press("Play a sample of Emma");
    expect(screen.getByText("No speakers or headphones were found.")).toBeTruthy();
  });

  test("chosen after its sample has paused the reading, it reads on", async () => {
    const app = await startText();
    await app.playback({ state: "playing", ...spoken(1) });
    await press("Heart Voice");
    await press("Play a sample of Emma");
    await app.playback({ state: "paused", ...spoken(1) });
    await app.sample("bf_emma");
    expect(app.backend.play).not.toHaveBeenCalled();
    await press(/^Emma/, "radio");
    expect(app.backend.setVoice).toHaveBeenCalledExactlyOnceWith("bf_emma");
    expect(app.backend.play).toHaveBeenCalledExactlyOnceWith();
  });

  test("chosen before the voices are here it is kept, and nothing is played", async () => {
    const setup = { state: "downloading", doneBytes: 1, totalBytes: 99 } as const;
    const app = await startText({ setup });
    await press("Heart Voice");
    await press(/^Emma/, "radio");
    expect(app.backend.setVoice).toHaveBeenCalledExactlyOnceWith("bf_emma");
    expect(app.backend.play).not.toHaveBeenCalled();
  });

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
    expect(screen.getByText("Play a sample. The voice you choose reads on at once.")).toBeTruthy();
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
