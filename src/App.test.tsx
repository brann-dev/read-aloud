// @vitest-environment happy-dom
import { createMemoryHistory } from "@tanstack/react-router";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, test, vi } from "vitest";

import { App } from "./App";
import { createFakeBackend, fakeOptions } from "./backend/fake";
import { connect, createQueryClient } from "./backend/live";
import type { Backend, Place, Playback, Setup, Spoken } from "./backend/types";
import { createAppRouter } from "./router";

type Options = { setup?: Setup } & Partial<Omit<Backend, "setup">>;

/** The app on a backend whose messages the test sends, so that nothing waits for a clock. */
function start({ setup = { state: "ready" }, ...overrides }: Options = {}) {
  let tellSetup: (setup: Setup) => void = () => undefined;
  let tellPlayback: (playback: Playback) => void = () => undefined;
  const calls = {
    startSetup: vi.fn<Backend["startSetup"]>(async () => undefined),
    play: vi.fn<Backend["play"]>(async () => undefined),
    pause: vi.fn<Backend["pause"]>(async () => undefined),
    setVoice: vi.fn<Backend["setVoice"]>(async () => undefined),
  };
  const backend: Backend = {
    ...createFakeBackend(fakeOptions("?fake=ready")),
    ...calls,
    setup: async () => setup,
    onSetup: (listener) => {
      tellSetup = listener;
      return () => undefined;
    },
    onPlayback: (listener) => {
      tellPlayback = listener;
      return () => undefined;
    },
    ...overrides,
  };
  const queryClient = createQueryClient();
  connect(backend, queryClient);
  const router = createAppRouter({ backend, queryClient }, createMemoryHistory());
  render(<App backend={backend} queryClient={queryClient} router={router} />);
  return {
    ...calls,
    setup: (next: Setup) => settled(() => tellSetup(next)),
    playback: (next: Playback) => settled(() => tellPlayback(next)),
    /** Without waiting for the page to be drawn again. */
    tellPlayback: (next: Playback) => tellPlayback(next),
  };
}

/** TanStack Query tells the screens of a change in the next turn of the event loop. */
async function settled(change: () => unknown): Promise<void> {
  await act(async () => {
    change();
    await new Promise((resolve) => setTimeout(resolve));
  });
}

const TEXT = "The Notebook\n\nOne is here. Two is here.\n\nThree is here.";

async function openPlayer(options?: Options) {
  const app = start(options);
  fireEvent.change(await screen.findByLabelText("Text"), { target: { value: TEXT } });
  fireEvent.click(screen.getByRole("button", { name: "Listen" }));
  await screen.findByRole("heading", { name: "The Notebook" });
  return app;
}

/** A sentence of the only chapter. */
const at = (sentence: number): Place => ({ chapter: 0, sentence });
const spoken = (sentence: number): Spoken => ({
  ...at(sentence),
  positionMs: 0,
  durationMs: 60_000,
  words: [{ start: 0, end: 3, startMs: 0, endMs: 60_000 }],
});
const sentence = (text: string): HTMLElement => screen.getByRole("button", { name: text });
const status = (): string | null => screen.getByRole("status").textContent;

beforeAll(() => {
  // Neither does anything without a layout, which this page does not have.
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  window.scrollBy = () => undefined;
  Element.prototype.scrollIntoView = () => undefined;
});
beforeEach(() => localStorage.clear());
afterEach(cleanup);

describe("the first run", () => {
  test("welcomes, starts the download and goes on to the text", async () => {
    const app = start({ setup: { state: "needed", totalBytes: 99_000_000 } });
    expect(await screen.findByText(/99 MB, about a minute/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Get started" }));
    expect(await screen.findByLabelText("Text")).toBeTruthy();
    expect(app.startSetup).toHaveBeenCalledOnce();
    await app.setup({ state: "downloading", doneBytes: 38_000_000, totalBytes: 99_000_000 });
    expect(screen.getByText("Getting the voices ready: 38 of 99 MB")).toBeTruthy();
    await app.setup({ state: "ready" });
    expect(screen.queryByText(/Getting the voices ready/)).toBeNull();
    expect(status()).toBe("The voices are ready.");
  });

  test("is over at once when the backend finds the voices after all", async () => {
    const app = start({ setup: { state: "needed", totalBytes: 99 } });
    await screen.findByRole("button", { name: "Get started" });
    await app.setup({ state: "downloading", doneBytes: 99, totalBytes: 99 });
    expect(await screen.findByLabelText("Text")).toBeTruthy();
    expect(screen.queryByText(/Getting the voices ready/)).toBeNull();
    await app.setup({ state: "ready" });
    expect(status()).toBe("");
  });

  test("a download that cannot start says so, and can be tried again", async () => {
    const startSetup = vi.fn<Backend["startSetup"]>(async () => {
      throw { kind: "offline", detail: "" };
    });
    start({ setup: { state: "needed", totalBytes: 99_000_000 }, startSetup });
    fireEvent.click(await screen.findByRole("button", { name: "Get started" }));
    const again = await screen.findByRole("button", { name: "Try again" });
    await settled(() => fireEvent.click(again));
    expect(startSetup).toHaveBeenCalledTimes(2);
    expect(await screen.findAllByText(/Check the internet connection/)).not.toHaveLength(0);
  });

  test("the player can be opened meanwhile, and Play comes when the voices do", async () => {
    const app = await openPlayer({
      setup: { state: "downloading", doneBytes: 80_000_000, totalBytes: 99_000_000 },
    });
    const waiting = screen.getByRole("button", { name: "Almost ready: 80 of 99 MB" });
    expect(waiting.getAttribute("aria-disabled")).toBe("true");
    expect(document.activeElement).toBe(waiting);
    fireEvent.click(waiting);
    fireEvent.click(sentence("One is here."));
    await app.setup({ state: "ready" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Play" }));
    expect(status()).toBe("Ready to play");
    expect(app.play).not.toHaveBeenCalled();
  });
});

describe("a text", () => {
  test("without words cannot be listened to, and it says why", async () => {
    start();
    const box = await screen.findByLabelText("Text");
    const listen = screen.getByRole("button", { name: "Listen" });
    expect(listen.getAttribute("aria-disabled")).toBe("true");
    fireEvent.change(box, { target: { value: "?! …" } });
    expect(listen.getAttribute("aria-describedby")).toBeTruthy();
    expect(screen.getAllByText("There are no words in this to read.")).not.toHaveLength(0);
    fireEvent.click(listen);
    expect(screen.queryByRole("heading", { name: "?! …" })).toBeNull();
  });

  test("is added to the library once, however often it is listened to", async () => {
    const backend = createFakeBackend(fakeOptions("?fake=ready"));
    const { addText, open, library } = backend;
    const calls = { addText: vi.fn(addText), open: vi.fn(open) };
    await openPlayer(calls);
    fireEvent.click(screen.getByRole("link", { name: "New text" }));
    fireEvent.click(await screen.findByRole("button", { name: "Listen" }));
    await screen.findByRole("heading", { name: "The Notebook" });
    expect(calls.addText).toHaveBeenCalledExactlyOnceWith(TEXT);
    expect(calls.open).toHaveBeenCalledTimes(2);
    expect((await library()).entries).toHaveLength(1);

    fireEvent.click(screen.getByRole("link", { name: "New text" }));
    fireEvent.change(await screen.findByLabelText("Text"), { target: { value: "Another." } });
    fireEvent.click(screen.getByRole("button", { name: "Listen" }));
    await waitFor(() => expect(calls.addText).toHaveBeenLastCalledWith("Another."));
  });

  test("opens at the sentence the listener was at, and Play carries on from it", async () => {
    const backend = createFakeBackend(fakeOptions("?fake=ready"));
    const play = vi.fn<Backend["play"]>(async () => undefined);
    await openPlayer({
      addText: backend.addText,
      open: async (id) => ({ ...(await backend.open(id)), sentence: 2 }),
      play,
    });
    expect(sentence("Two is here.").getAttribute("aria-current")).toBe("true");
    await settled(() => fireEvent.click(screen.getByRole("button", { name: "Play" })));
    expect(play).toHaveBeenLastCalledWith(at(2));
  });

  test("that the backend refuses shows what it said, on request", async () => {
    start({
      addText: async () => {
        throw new Error("the text is too long");
      },
    });
    fireEvent.change(await screen.findByLabelText("Text"), { target: { value: "Hello." } });
    fireEvent.click(screen.getByRole("button", { name: "Listen" }));
    expect(await screen.findByText("Details")).toBeTruthy();
    expect(screen.getByText("the text is too long").closest("details")?.open).toBe(false);
  });
});

describe("the player", () => {
  test("marks the sentence and the word being spoken", async () => {
    const app = await openPlayer();
    expect(sentence("The Notebook").getAttribute("aria-current")).toBe("true");
    await app.playback({ state: "playing", ...spoken(1) });
    const one = sentence("One is here.");
    expect(one.getAttribute("aria-current")).toBe("true");
    expect(one.querySelector("[data-word]")?.textContent).toBe("One");
    expect(document.querySelectorAll("[aria-current]")).toHaveLength(1);
  });

  test("plays from a sentence that is pressed, and steps from where it was asked to go", async () => {
    const app = await openPlayer();
    const forward = screen.getByRole("button", { name: "Forward a sentence" });
    // Quicker than the backend can say where it is.
    await settled(() => {
      fireEvent.click(sentence("One is here."));
      fireEvent.click(forward);
      fireEvent.click(forward);
    });
    expect(app.play.mock.calls).toEqual([[at(1)], [at(2)], [at(3)]]);
    await app.playback({ state: "preparing", ...at(3) });
    expect(status()).toBe("Getting ready…");
  });

  test("steps on from the backend's last word, drawn or not", async () => {
    const app = await openPlayer();
    const forward = screen.getByRole("button", { name: "Forward a sentence" });
    await settled(() => {
      fireEvent.click(forward);
      app.tellPlayback({ state: "preparing", ...at(1) });
      fireEvent.click(forward);
    });
    expect(app.play.mock.calls).toEqual([[at(1)], [at(2)]]);
  });

  test("has one tab stop in the text", async () => {
    const app = await openPlayer();
    await app.playback({ state: "playing", ...spoken(2) });
    const stops = [...document.querySelectorAll('[data-sentence][tabindex="0"]')];
    expect(stops).toEqual([sentence("Two is here.")]);
  });

  test("says why it waits: a start, or having caught up", async () => {
    const app = await openPlayer();
    await app.playback({ state: "preparing", ...at(0) });
    expect(status()).toBe("Getting ready…");
    await app.playback({ state: "playing", ...spoken(0) });
    await app.playback({ state: "preparing", ...at(1) });
    expect(status()).toBe("Catching up…");
  });

  test("offers another try at the sentence that failed", async () => {
    const app = await openPlayer();
    const problem = { kind: "no-speakers", detail: "ALSA lib pcm.c" } as const;
    await app.playback({ state: "failed", ...at(2), problem });
    expect(screen.getAllByText("No speakers or headphones were found.")).not.toHaveLength(0);
    expect(screen.queryByText("ALSA lib pcm.c")).toBeNull();
    await settled(() => fireEvent.click(screen.getByRole("button", { name: "Try again" })));
    expect(app.play).toHaveBeenLastCalledWith(at(2));
  });

  test("a command that is refused is shown like any other failure", async () => {
    await openPlayer({
      play: async () => {
        throw new Error("no such command");
      },
    });
    fireEvent.click(screen.getByRole("button", { name: "Play" }));
    expect(await screen.findByRole("button", { name: "Try again" })).toBeTruthy();
    expect(screen.getByText("no such command").closest("details")).not.toBeNull();
  });

  test("at the end it can be heard again from the start", async () => {
    const app = await openPlayer();
    await app.playback({ state: "finished" });
    expect(screen.getByRole("heading", { name: "That’s the end." })).toBeTruthy();
    await settled(() => fireEvent.click(screen.getByRole("button", { name: "Listen again" })));
    expect(app.play).toHaveBeenLastCalledWith(at(0));
  });

  test("at the end the controls are still there, and Play starts it again", async () => {
    const app = await openPlayer();
    await app.playback({ state: "finished" });
    expect(await screen.findByRole("button", { name: "Voice Heart" })).toBeTruthy();
    expect(screen.getByRole("button", { name: /Text size/ })).toBeTruthy();
    expect(screen.queryByText(/ left$/)).toBeNull();
    await settled(() => fireEvent.click(screen.getByRole("button", { name: "Play" })));
    expect(app.play).toHaveBeenLastCalledWith(at(0));
  });

  test("leaving it pauses the voice", async () => {
    const app = await openPlayer();
    await app.playback({ state: "playing", ...spoken(1) });
    fireEvent.click(screen.getByRole("link", { name: "New text" }));
    const box = await screen.findByLabelText<HTMLTextAreaElement>("Text");
    expect(app.pause).toHaveBeenCalledOnce();
    expect(box.value).toBe(TEXT);
  });
});

describe("the settings", () => {
  test("a voice is chosen from a list, and the button names it", async () => {
    const app = await openPlayer();
    const button = await screen.findByRole("button", { name: "Voice Heart" });
    fireEvent.click(button);
    const list = within(screen.getByRole("dialog", { name: "Voice" }));
    expect(document.activeElement).toBe(list.getByRole("radio", { name: /Heart/ }));
    fireEvent.click(list.getByRole("radio", { name: /George.*British man/ }));
    await waitFor(() => expect(app.setVoice).toHaveBeenCalledWith("bm_george"));
    expect(button.textContent).toBe("Voice George");
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("heading", { name: "The Notebook" })).toBeTruthy();
    expect(document.activeElement).toBe(button);
  });

  test.each<[string, Playback]>([
    ["before anything was read", { state: "idle", ...at(0) }],
    ["while it is paused", { state: "paused", ...spoken(1) }],
    ["after the end", { state: "finished" }],
  ])("a voice chosen %s is heard at once", async (_case, playback) => {
    const app = await openPlayer();
    await app.playback(playback);
    fireEvent.click(await screen.findByRole("button", { name: "Voice Heart" }));
    expect(screen.getByText("Choose one to hear it.")).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: /George/ }));
    await waitFor(() => expect(app.play).toHaveBeenCalledOnce());
    // From where it stood: the backend knows the place, and starts again after the end.
    expect(app.play).toHaveBeenLastCalledWith();
    expect(app.setVoice).toHaveBeenCalledWith("bm_george");
  });

  test("a voice chosen while it reads is left to the backend, which says the sentence again", async () => {
    const app = await openPlayer();
    await app.playback({ state: "playing", ...spoken(1) });
    fireEvent.click(await screen.findByRole("button", { name: "Voice Heart" }));
    fireEvent.click(screen.getByRole("radio", { name: /George/ }));
    await waitFor(() => expect(app.setVoice).toHaveBeenCalledWith("bm_george"));
    await settled(() => undefined);
    expect(app.play).not.toHaveBeenCalled();
  });

  test.each([
    ["refused: the one before is still in use", "af_heart", "Voice Heart"],
    ["in use but not saved for the next start", "bm_george", "Voice George"],
  ])("a voice that is %s", async (_case, inUse, named) => {
    const voice = vi.fn<Backend["voice"]>(async () => inUse).mockResolvedValueOnce("af_heart");
    await openPlayer({
      voice,
      setVoice: async () => {
        throw new Error("the disk is full");
      },
    });
    const button = await screen.findByRole("button", { name: "Voice Heart" });
    fireEvent.click(button);
    fireEvent.click(screen.getByRole("radio", { name: /George/ }));
    expect(await screen.findByText("the disk is full")).toBeTruthy();
    await waitFor(() => expect(button.textContent).toBe(named));
    expect(voice).toHaveBeenCalledTimes(2);
  });

  test("the text size is kept for the next time", async () => {
    await openPlayer();
    fireEvent.click(screen.getByRole("button", { name: "Text size Medium" }));
    fireEvent.click(screen.getByRole("radio", { name: "Extra large" }));
    expect(document.querySelector("article")?.dataset["size"]).toBe("largest");
    cleanup();
    await openPlayer();
    expect(screen.getByRole("button", { name: "Text size Extra large" })).toBeTruthy();
  });
});

test("a backend that does not answer is a page with a way on, not an empty window", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const backend = { ...createFakeBackend(fakeOptions("")), setup: vi.fn<Backend["setup"]>() };
  backend.setup.mockRejectedValueOnce(new Error("the window has no backend"));
  backend.setup.mockResolvedValue({ state: "ready" });
  const queryClient = createQueryClient();
  const router = createAppRouter({ backend, queryClient }, createMemoryHistory());
  render(<App backend={backend} queryClient={queryClient} router={router} />);
  fireEvent.click(await screen.findByRole("button", { name: "Try again" }));
  expect(await screen.findByLabelText("Text")).toBeTruthy();
  vi.restoreAllMocks();
});
