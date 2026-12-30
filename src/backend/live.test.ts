import { expect, test } from "vitest";

import { createFakeBackend, fakeOptions } from "./fake";
import {
  connect,
  createQueryClient,
  keys,
  libraryQuery,
  playbackQuery,
  readingQuery,
  setupQuery,
  sleepTimerQuery,
} from "./live";
import type { Backend, Playback, Setup } from "./types";

/** A backend whose answers and messages the test sends by hand. */
function byHand() {
  let tellSetup: (setup: Setup) => void = () => undefined;
  let tellPlayback: (playback: Playback) => void = () => undefined;
  let answer: (setup: Setup) => void = () => undefined;
  const backend: Backend = {
    ...createFakeBackend(fakeOptions("")),
    setup: () => new Promise((resolve) => (answer = resolve)),
    onSetup: (listener) => {
      tellSetup = listener;
      return () => (tellSetup = () => undefined);
    },
    onPlayback: (listener) => {
      tellPlayback = listener;
      return () => (tellPlayback = () => undefined);
    },
  };
  return {
    backend,
    answer: (setup: Setup) => answer(setup),
    tellSetup: (setup: Setup) => tellSetup(setup),
    tellPlayback: (playback: Playback) => tellPlayback(playback),
  };
}

test("what the backend sends replaces what is in the cache", () => {
  const { backend, tellSetup } = byHand();
  const client = createQueryClient();
  connect(backend, client);
  tellSetup({ state: "downloading", doneBytes: 1, totalBytes: 9 });
  tellSetup({ state: "ready" });
  expect(client.getQueryData(keys.setup)).toEqual({ state: "ready" });
});

test("a change that comes while the first question is under way is not undone by its answer", async () => {
  const { backend, answer, tellSetup } = byHand();
  const client = createQueryClient();
  connect(backend, client);
  const asked = client.ensureQueryData(setupQuery(backend));
  await Promise.resolve();
  tellSetup({ state: "ready" });
  answer({ state: "downloading", doneBytes: 1, totalBytes: 9 });
  expect(await asked).toEqual({ state: "ready" });
  expect(client.getQueryData(keys.setup)).toEqual({ state: "ready" });
});

test("playback is kept with what was learned from the messages before", async () => {
  const { backend, tellPlayback } = byHand();
  const client = createQueryClient();
  connect(backend, client);
  await client.ensureQueryData(playbackQuery(backend));
  tellPlayback({ state: "playing", chapter: 0, sentence: 0, positionMs: 0, durationMs: 900, words: [] });
  tellPlayback({ state: "preparing", chapter: 0, sentence: 1 });
  expect(client.getQueryData(playbackQuery(backend).queryKey)).toMatchObject({
    playback: { state: "preparing", sentence: 1 },
    durations: new Map([[0, 900]]),
    behind: true,
  });
});

test("the library and the document that is read are kept as they change", async () => {
  const backend = createFakeBackend(fakeOptions("?fake=ready"));
  const client = createQueryClient();
  connect(backend, client);
  expect((await client.ensureQueryData(libraryQuery(backend))).entries).toEqual([]);
  expect(await client.ensureQueryData(readingQuery(backend))).toBeNull();

  const { id } = await backend.addText("One here.");
  await backend.open(id);
  const kept = () => client.getQueryData(libraryQuery(backend).queryKey);
  expect(kept()?.entries.map((entry) => entry.title)).toEqual(["One here"]);
  expect(kept()?.lastOpened).toBe(id);
  const reading = () => client.getQueryData(readingQuery(backend).queryKey);
  expect(reading()).toEqual({ id, title: "One here", chapter: 0 });
  await backend.remove(id);
  expect(reading()).toBeNull();
});

test("the sleep timer is off, and what it was set to is kept as it changes", async () => {
  const backend = createFakeBackend(fakeOptions("?fake=ready"));
  const client = createQueryClient();
  connect(backend, client);
  const off = { choice: "off", minutesLeft: null };
  expect(await client.ensureQueryData(sleepTimerQuery(backend))).toEqual(off);
  await backend.setSleepTimer(30);
  expect(client.getQueryData(keys.sleepTimer)).toEqual({ choice: 30, minutesLeft: 30 });
  await backend.setSleepTimer("off");
  expect(client.getQueryData(keys.sleepTimer)).toEqual(off);
});

test("nothing is heard after disconnecting", () => {
  const { backend, tellSetup } = byHand();
  const client = createQueryClient();
  connect(backend, client)();
  tellSetup({ state: "ready" });
  expect(client.getQueryData(keys.setup)).toBeUndefined();
});
