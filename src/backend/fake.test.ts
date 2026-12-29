import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { createFakeBackend, fakeOptions } from "./fake";
import type { Backend, Playback, Setup } from "./types";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

function backendOf(asked: string): { backend: Backend; setups: Setup[]; playbacks: Playback[] } {
  const backend = createFakeBackend(fakeOptions(`?fake=${asked}`));
  const setups: Setup[] = [];
  const playbacks: Playback[] = [];
  backend.onSetup((setup) => setups.push(setup));
  backend.onPlayback((playback) => playbacks.push(playback));
  return { backend, setups, playbacks };
}

test("the download counts up and ends in ready", async () => {
  const { backend, setups } = backendOf("");
  expect((await backend.setup()).state).toBe("needed");
  expect(await backend.voices()).toEqual([]);
  await backend.startSetup();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(setups[0]).toMatchObject({ state: "downloading", doneBytes: 0 });
  expect(setups.at(-1)).toEqual({ state: "ready" });
  expect(await backend.voices()).not.toEqual([]);
});

test("a forced failure says which one, and trying again fails again", async () => {
  const { backend, setups } = backendOf("no-space");
  for (const _ of ["first", "again"]) {
    await backend.startSetup();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(setups.at(-1)).toMatchObject({ state: "failed", problem: { kind: "no-space" } });
  }
});

test("a document is spoken to its end", async () => {
  const { backend, playbacks } = backendOf("ready");
  await backend.open("One. Two.");
  await backend.play();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(playbacks.map((playback) => playback.state)).toEqual([
    "idle",
    "preparing",
    "playing",
    "playing",
    "finished",
  ]);
});

test("a pause keeps the place, and playing carries on from it", async () => {
  const { backend, playbacks } = backendOf("ready");
  await backend.open("One long enough sentence to pause in.");
  await backend.play();
  await vi.advanceTimersByTimeAsync(1200);
  await backend.pause();
  expect(playbacks.at(-1)).toMatchObject({ state: "paused", positionMs: 500 });
  await vi.advanceTimersByTimeAsync(5000);
  await backend.play();
  expect(playbacks.at(-1)).toMatchObject({ state: "playing", positionMs: 500 });
});

test("a pause before the sentence is ready has no length, as on the Rust side", async () => {
  const { backend, playbacks } = backendOf("ready");
  await backend.open("One.");
  await backend.play();
  await backend.pause();
  expect(playbacks.at(-1)).toMatchObject({ state: "paused", durationMs: 0, words: [] });
  await backend.play();
  expect(playbacks.at(-1)).toMatchObject({ state: "preparing", sentence: 0 });
});

test("without speakers playing fails, at the sentence that was asked for", async () => {
  const { backend, playbacks } = backendOf("no-speakers");
  await backend.open("One. Two.");
  await backend.play(1);
  expect(playbacks.at(-1)).toMatchObject({
    state: "failed",
    sentence: 1,
    problem: { kind: "no-speakers" },
  });
});
