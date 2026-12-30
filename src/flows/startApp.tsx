/** For the tests of the flows: the whole app, on the made-up backend. */
import { createMemoryHistory } from "@tanstack/react-router";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";

import { App } from "../App";
import { createFakeBackend, fakeOptions } from "../backend/fake";
import { connect, createQueryClient } from "../backend/live";
import type {
  Backend,
  Library,
  Place,
  Playback,
  Problem,
  Reading,
  Setup,
  SleepTimer,
  Spoken,
} from "../backend/types";
import { createAppRouter } from "../router";

type Options = {
  /** What `?fake=` would say. */
  fake?: string;
  setup?: Setup;
  /** Where to begin, instead of the start. */
  at?: string;
  /** What is wrong with the library as a whole. */
  trouble?: Problem;
  /** The messages about the library wait until the test lets them through with `library()`. */
  holdLibrary?: boolean;
} & Partial<Omit<Backend, "setup">>;

/**
 * The app on a backend whose messages about the voices, their samples and the playback the
 * test sends, so that nothing waits for a clock. The library is the made-up one, and works.
 */
export function startApp({
  fake = "ready",
  setup = { state: "ready" },
  at = "/",
  trouble,
  holdLibrary = false,
  ...overrides
}: Options = {}) {
  const heldBack: Array<() => void> = [];
  let tellReading: (reading: Reading | null) => void = () => undefined;
  let tellSetup: (setup: Setup) => void = () => undefined;
  let tellPlayback: (playback: Playback) => void = () => undefined;
  let tellSleepTimer: (timer: SleepTimer) => void = () => undefined;
  let tellSample: (voiceId: string | null) => void = () => undefined;
  const made = createFakeBackend(fakeOptions(`?fake=${fake}`));
  const troubled = (library: Library): Library =>
    trouble === undefined ? library : { ...library, problem: trouble };
  const backend = {
    ...made,
    startSetup: vi.fn<Backend["startSetup"]>(async () => undefined),
    play: vi.fn<Backend["play"]>(async () => undefined),
    pause: vi.fn<Backend["pause"]>(async () => undefined),
    setVoice: vi.fn<Backend["setVoice"]>(async () => undefined),
    sample: vi.fn<Backend["sample"]>(async () => undefined),
    stopSample: vi.fn<Backend["stopSample"]>(async () => undefined),
    onSample: (listener: (voiceId: string | null) => void) => {
      tellSample = listener;
      return () => undefined;
    },
    onSleepTimer: (listener: (timer: SleepTimer) => void) => {
      tellSleepTimer = listener;
      return () => undefined;
    },
    setSpeed: vi.fn<Backend["setSpeed"]>(async () => undefined),
    open: vi.fn(made.open),
    view: vi.fn(made.view),
    addText: vi.fn(made.addText),
    addFile: vi.fn(made.addFile),
    addLink: vi.fn(made.addLink),
    library: async () => troubled(await made.library()),
    onLibrary: (listener: (library: Library) => void) =>
      made.onLibrary((library) => {
        const tell = (): void => listener(troubled(library));
        if (holdLibrary) heldBack.push(tell);
        else tell();
      }),
    onReading: (listener: (reading: Reading | null) => void) => {
      tellReading = listener;
      return made.onReading(listener);
    },
    setup: async () => setup,
    onSetup: (listener: (setup: Setup) => void) => {
      tellSetup = listener;
      return () => undefined;
    },
    onPlayback: (listener: (playback: Playback) => void) => {
      tellPlayback = listener;
      return () => undefined;
    },
    ...overrides,
  };
  const queryClient = createQueryClient();
  connect(backend, queryClient);
  const history = createMemoryHistory({ initialEntries: [at] });
  const router = createAppRouter({ backend, queryClient }, history);
  render(<App backend={backend} queryClient={queryClient} router={router} />);
  return {
    backend,
    path: () => router.state.location.pathname,
    setup: (next: Setup) => settled(() => tellSetup(next)),
    playback: (next: Playback) => settled(() => tellPlayback(next)),
    sleepTimer: (next: SleepTimer) => settled(() => tellSleepTimer(next)),
    sample: (next: string | null) => settled(() => tellSample(next)),
    reading: (next: Reading | null) => settled(() => tellReading(next)),
    /** Lets through what the backend has said about the library since the last time. */
    library: () => settled(() => heldBack.splice(0).forEach((tell) => tell())),
    /** Without waiting for the page to be drawn again. */
    tellPlayback: (next: Playback) => tellPlayback(next),
  };
}

/**
 * Does something, and waits until what comes of it is drawn. TanStack Query tells the screens
 * of a change in the next turn of the event loop, and a page that asks for a text only then
 * asks for it, and is told in the one after.
 */
export async function settled(change: () => unknown): Promise<void> {
  await act(async () => change());
  for (let turn = 0; turn < 3; turn += 1) {
    await act(() => new Promise((resolve) => setTimeout(resolve)));
  }
}

/** Presses the button of this name, and waits for what comes of it. */
export async function press(name: string | RegExp, role = "button"): Promise<void> {
  const [button] = await screen.findAllByRole(role, { name });
  await settled(() => button !== undefined && fireEvent.click(button));
}

export async function pressKey(key: string, more: KeyboardEventInit = {}): Promise<void> {
  await settled(() => fireEvent.keyDown(document.activeElement ?? document.body, { key, ...more }));
}

/** The entry of the library that has this title. */
export const row = (title: string | RegExp): HTMLElement => {
  const named = typeof title === "string" ? new RegExp(`^${title}`) : title;
  return within(screen.getByRole("navigation", { name: "Library" })).getByRole("link", { name: named });
};

export const place = (sentence: number, chapter = 0): Place => ({ chapter, sentence });
export const spoken = (sentence: number, chapter = 0): Spoken => ({
  ...place(sentence, chapter),
  positionMs: 0,
  durationMs: 60_000,
  words: [{ start: 0, end: 3, startMs: 0, endMs: 60_000 }],
});
export const sentence = (text: string | RegExp): HTMLElement => screen.getByRole("button", { name: text });
/** What a screen reader was told last, and what it was told before that. */
export const status = (): string => said().at(-1) ?? "";
export const said = (): string[] =>
  [...screen.getByRole("status").children].map(({ textContent }) => textContent ?? "");

/** Call it once in a file of tests. */
export function setUpWindow(): void {
  beforeEach(() => {
    localStorage.clear();
    // Neither does anything without a layout, which this window does not have.
    vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
    Element.prototype.scrollBy = () => undefined;
    Element.prototype.scrollIntoView = () => undefined;
    makeNarrow(false);
  });
  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });
}

/** Whether the window is as wide as a phone. The stylesheets are not there to notice. */
export function makeNarrow(narrow: boolean): void {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: narrow && query.includes("max-width"),
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }));
}
