import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { createFakeBackend, fakeOptions } from "./fake";
import type { Backend, Document, Entry, Playback, Setup, SleepTimer } from "./types";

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

const openText = async (backend: Backend, text: string): Promise<Document> =>
  backend.open((await backend.addText(text)).id);

const entryNamed = async (backend: Backend, title: string): Promise<Entry | undefined> =>
  (await backend.library()).entries.find((entry) => entry.title === title);

test("the download counts up and ends in ready", async () => {
  const { backend, setups } = backendOf("");
  expect((await backend.setup()).state).toBe("needed");
  await backend.startSetup();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(setups[0]).toMatchObject({ state: "downloading", doneBytes: 0 });
  expect(setups.at(-1)).toEqual({ state: "ready" });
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
  await openText(backend, "One. Two.");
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

test("on a slow computer a sentence is heard before the end of it is there", async () => {
  const { backend, playbacks } = backendOf("ready,slow");
  await openText(backend, "One long enough sentence to be made in halves.");
  await backend.play();
  await vi.advanceTimersByTimeAsync(20_000);
  const said = playbacks.flatMap((playback) => (playback.state === "playing" ? [playback] : []));
  expect(said.map(({ words }) => words.length)).toEqual([5, 9]);
  const [half, whole] = said;
  expect(whole?.words.slice(0, 5)).toEqual(half?.words);
  // The second half is there before the voice comes to it.
  expect(whole?.positionMs).toBeLessThan(half?.words.at(-1)?.endMs ?? 0);
  expect(playbacks.at(-1)?.state).toBe("finished");
});

test("a pause keeps the place, and playing carries on from it", async () => {
  const { backend, playbacks } = backendOf("ready");
  await openText(backend, "One long enough sentence to pause in.");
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
  await openText(backend, "One.");
  await backend.play();
  await backend.pause();
  expect(playbacks.at(-1)).toMatchObject({ state: "paused", durationMs: 0, words: [] });
  await backend.play();
  expect(playbacks.at(-1)).toMatchObject({ state: "preparing", sentence: 0 });
});

test("without speakers playing fails, at the sentence that was asked for", async () => {
  const { backend, playbacks } = backendOf("no-speakers");
  await openText(backend, "One. Two.");
  await backend.play({ chapter: 0, sentence: 1 });
  expect(playbacks.at(-1)).toMatchObject({
    state: "failed",
    sentence: 1,
    problem: { kind: "no-speakers" },
  });
});

test("a sample is heard before the voices are there, and makes way for another", async () => {
  const { backend } = backendOf("");
  expect(await backend.voices()).toHaveLength(12);
  const heard: (string | null)[] = [];
  backend.onSample((voice) => heard.push(voice));
  await backend.sample("af_heart");
  await vi.advanceTimersByTimeAsync(3000);
  await backend.sample("bm_george");
  await vi.advanceTimersByTimeAsync(3000);
  expect(heard).toEqual(["af_heart", null, "bm_george"]);
  await vi.advanceTimersByTimeAsync(3000);
  expect(heard.at(-1)).toBeNull();
});

test("a sample pauses the reading, and play stops the sample", async () => {
  const { backend, playbacks } = backendOf("ready");
  const heard: (string | null)[] = [];
  backend.onSample((voice) => heard.push(voice));
  await openText(backend, "One long enough sentence to be paused.");
  await backend.play();
  await vi.advanceTimersByTimeAsync(1000);
  await backend.sample("af_heart");
  await vi.advanceTimersByTimeAsync(10_000);
  expect(playbacks.at(-1)).toMatchObject({ state: "paused" });
  await backend.sample("af_heart");
  await backend.play();
  expect(heard).toEqual(["af_heart", null, "af_heart", null]);
  expect(playbacks.at(-1)).toMatchObject({ state: "playing" });
});

test("without speakers a sample is refused", async () => {
  const { backend } = backendOf("no-speakers");
  await expect(backend.sample("af_heart")).rejects.toMatchObject({ kind: "no-speakers" });
});

test("a new speed says the sentence again, and in less time", async () => {
  const { backend, playbacks } = backendOf("ready");
  await openText(backend, "One long enough sentence to change the speed in.");
  await backend.play();
  await vi.advanceTimersByTimeAsync(1000);
  const before = playbacks.at(-1);
  await backend.setSpeed(2);
  expect(playbacks.at(-1)).toMatchObject({ state: "preparing", sentence: 0 });
  await vi.advanceTimersByTimeAsync(700);
  const durationMs = before?.state === "playing" ? before.durationMs / 2 : 0;
  expect(playbacks.at(-1)).toMatchObject({ state: "playing", positionMs: 0, durationMs });
  expect(await backend.speed()).toBe(2);
});

test("reading goes on into the next chapter, and says so before it says a sentence of it", async () => {
  const { backend } = backendOf("library");
  const said: string[] = [];
  backend.onReading((reading) => said.push(`chapter ${reading?.chapter}`));
  backend.onPlayback((now) => said.push("chapter" in now ? `${now.chapter}.${now.sentence}` : now.state));
  const { id } = (await entryNamed(backend, "The Lighthouse")) ?? { id: 0 };
  const document = await backend.open(id);
  expect(document).toMatchObject({ chapter: 1, sentence: 2 });
  expect(document.chapters.map(({ title }) => title)).toEqual(["The Tower", "The Stairs", "The Notebook"]);
  await backend.play();
  await vi.advanceTimersByTimeAsync(60_000);
  // Idle, preparing and playing are all at the first of them.
  expect(said).toEqual([
    ...["chapter 1", "1.2", "1.2", "1.2", "1.3"],
    ...["chapter 2", "2.0", "2.1", "2.2", "finished"],
  ]);
  expect(await entryNamed(backend, "The Lighthouse")).toMatchObject({ progress: { state: "finished" } });
});

test("looking at another document leaves the one that is read alone", async () => {
  const { backend, playbacks } = backendOf("ready");
  const other = await backend.addText("Something else.");
  const { id } = await openText(backend, "One. Two.");
  await backend.play();
  const before = playbacks.length;
  expect(await backend.view(other.id)).toMatchObject({ title: "Something else", sentence: 0 });
  expect(playbacks).toHaveLength(before);
  expect(await backend.reading()).toEqual({ id, title: "One. Two", chapter: 0 });
});

test("the sleep timer counts minutes of listening, and pauses at the end of a sentence", async () => {
  const { backend, playbacks } = backendOf("ready");
  const told: SleepTimer[] = [];
  backend.onSleepTimer((timer) => told.push(timer));
  expect(await backend.sleepTimer()).toEqual({ choice: "off", minutesLeft: null });
  await openText(backend, "One sentence that is said again and again. ".repeat(1000));
  await backend.setSleepTimer(15);
  await backend.play();
  await vi.advanceTimersByTimeAsync(4.5 * 60_000);
  await backend.pause();
  await vi.advanceTimersByTimeAsync(60 * 60_000);
  expect(await backend.sleepTimer()).toEqual({ choice: 15, minutesLeft: 11 });
  await backend.play();
  await vi.advanceTimersByTimeAsync(11 * 60_000);
  expect(told.map(({ minutesLeft }) => minutesLeft)).toEqual([
    ...[15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1],
    null,
  ]);
  expect(playbacks.at(-1)).toMatchObject({ state: "paused", positionMs: 0, durationMs: 0 });
  expect(told.at(-1)).toEqual({ choice: "off", minutesLeft: null });
});

test("the sleep timer can pause at the end of the chapter, and play goes on into the next", async () => {
  const { backend, playbacks } = backendOf("library");
  const { id } = (await entryNamed(backend, "The Lighthouse")) ?? { id: 0 };
  await backend.open(id);
  await backend.setSleepTimer("end-of-chapter");
  await backend.play();
  await vi.advanceTimersByTimeAsync(60_000);
  expect(playbacks.at(-1)).toMatchObject({ state: "paused", chapter: 2, sentence: 0 });
  expect(await backend.reading()).toMatchObject({ chapter: 2 });
  expect(await backend.sleepTimer()).toMatchObject({ choice: "off" });
  await backend.play();
  await vi.advanceTimersByTimeAsync(60_000);
  expect(playbacks.at(-1)).toEqual({ state: "finished" });
});

test("the place is kept, and shown as how much is left", async () => {
  const { backend } = backendOf("ready");
  const { id } = await openText(backend, "One. Two. Three.");
  expect(await entryNamed(backend, "One. Two. Three")).toMatchObject({ progress: { state: "not-started" } });
  await backend.play({ chapter: 0, sentence: 2 });
  await vi.advanceTimersByTimeAsync(800);
  await backend.pause();
  expect(await entryNamed(backend, "One. Two. Three")).toMatchObject({
    progress: { state: "started", leftMs: 6 * 57, chapter: 0, chapters: 1 },
  });
  expect(await backend.view(id)).toMatchObject({ sentence: 2 });
});

test("removing the document that is read stops it", async () => {
  const { backend, playbacks } = backendOf("ready");
  const { id } = await openText(backend, "One. Two.");
  await backend.play();
  await backend.remove(id);
  await vi.advanceTimersByTimeAsync(10_000);
  expect(playbacks.at(-1)).toEqual({ state: "idle", chapter: 0, sentence: 0 });
  expect(await backend.reading()).toBeNull();
  await expect(backend.open(id)).rejects.toMatchObject({ kind: "other" });
});

test("a text with no words in it is refused", async () => {
  const { backend } = backendOf("ready");
  await expect(backend.addText("?! …")).rejects.toMatchObject({ kind: "no-words" });
  expect((await backend.library()).entries).toEqual([]);
});

test("a filled library has an entry in every state", async () => {
  const { backend } = backendOf("library");
  const { entries, lastOpened } = await backend.library();
  expect(new Set(entries.map(({ state }) => state))).toEqual(new Set(["ready", "reading", "failed"]));
  const progress = entries.flatMap((entry) => (entry.state === "ready" ? [entry.progress.state] : []));
  expect(new Set(progress)).toEqual(new Set(["not-started", "started", "finished"]));
  expect(entries[0]?.id).toBe(lastOpened);
});

test("a file is in the list at once, and can be opened when it has been read in", async () => {
  const { backend } = backendOf("ready");
  const entry = await backend.addFile("notes.txt", new TextEncoder().encode("My notes\n\nBuy milk."));
  expect(entry).toMatchObject({ title: "notes", source: "notes.txt", kind: "text", state: "reading" });
  await expect(backend.open(entry.id)).rejects.toMatchObject({ kind: "other" });
  await vi.advanceTimersByTimeAsync(2000);
  expect(await entryNamed(backend, "My notes")).toMatchObject({ id: entry.id, state: "ready" });
  expect((await backend.open(entry.id)).sentences).toHaveLength(2);
});

test("a file of a kind it does not know, or with nothing in it, has failed", async () => {
  const { backend } = backendOf("ready");
  await backend.addFile("photo.png", new Uint8Array([1]));
  await backend.addFile("empty.txt", new Uint8Array());
  await vi.advanceTimersByTimeAsync(2000);
  expect(await entryNamed(backend, "photo")).toMatchObject({ problem: { kind: "unknown-file" } });
  expect(await entryNamed(backend, "empty")).toMatchObject({ problem: { kind: "no-words" } });
});

test("a heading is a sentence, and the document says which paragraphs are headings", async () => {
  const { backend } = backendOf("ready");
  const story = await backend.open((await backend.addStory()).id);
  expect(story.headings).toEqual([0]);
  expect(story.sentences[0]).toMatchObject({ text: "The Kettle", paragraph: 0 });
  expect((await openText(backend, "Pasted\n\nOne here.")).headings).toEqual([]);

  const { id } = await backend.addFile("tower.epub", new Uint8Array([1]));
  await vi.advanceTimersByTimeAsync(2000);
  const chapter = await backend.view(id, 1);
  expect(chapter.headings).toEqual([0]);
  expect(chapter.sentences[0]?.text).toBe(chapter.chapters[1]?.title);
});

test("a file that failed cannot be tried again, as on the Rust side", async () => {
  const { backend } = backendOf("ready");
  const { id } = await backend.addFile("empty.txt", new Uint8Array());
  await vi.advanceTimersByTimeAsync(2000);
  await expect(backend.retry(id)).rejects.toMatchObject({ kind: "other" });
  expect(await entryNamed(backend, "empty")).toMatchObject({ state: "failed" });
});

test("a link is called by its address until its page has been read in", async () => {
  const { backend } = backendOf("ready");
  const entry = await backend.addLink("https://example.org/a");
  expect(entry).toMatchObject({ title: "https://example.org/a", source: "example.org", kind: "web" });
  expect(await backend.retry(entry.id)).toEqual(entry);
  await vi.advanceTimersByTimeAsync(2000);
  expect(await entryNamed(backend, "The Kettle")).toMatchObject({ id: entry.id, state: "ready" });
});

test.each([
  ["unknown-file", "unknown-file"],
  ["copy-protected", "copy-protected"],
  ["password", "password"],
  ["too-large", "too-large"],
  ["pictures-only", "pictures-only"],
  ["no-article", "no-article"],
  ["page-unreachable", "page-unreachable"],
  ["no-words", "no-words"],
  ["unreadable", "other"],
])("reading in can be made to fail with %s, and trying again fails again", async (asked, kind) => {
  const { backend } = backendOf(`ready,${asked}`);
  const { id } = await backend.addLink("https://example.org/a");
  const state = async () => (await backend.library()).entries[0];
  await vi.advanceTimersByTimeAsync(2000);
  expect(await state()).toMatchObject({ id, state: "failed", problem: { kind } });
  expect(await backend.retry(id)).toMatchObject({ id, state: "reading" });
  await vi.advanceTimersByTimeAsync(2000);
  expect(await state()).toMatchObject({ id, state: "failed", problem: { kind } });
});

test("what is saved goes through its chapters, waits for the one before it, and can be stopped", async () => {
  const { backend } = backendOf("desk");
  const { saver } = backend;
  if (saver === null) throw new Error("there is one at a computer");
  const seen: string[] = [];
  saver.onChange((savings) => seen.push(savings.map(({ id, state }) => `${id} ${state}`).join()));
  await saver.start(4);
  await saver.start(3);
  await vi.advanceTimersByTimeAsync(3000);
  expect(seen).toContain("4 running,3 waiting");
  expect(seen.at(-1)).toBe("4 finished,3 running");
  await vi.advanceTimersByTimeAsync(60_000);
  await saver.stop(3);
  const book = (await saver.state())[1];
  expect(book).toMatchObject({ title: "Middlemarch", chapters: 86, state: "stopped" });
  expect(book?.done).toBeGreaterThan(5);
  await saver.carryOn(3);
  await vi.advanceTimersByTimeAsync(300_000);
  expect(seen.at(-1)).toBe("4 finished,3 finished");
  await backend.remove(3);
  expect((await saver.state()).map(({ id }) => id)).toEqual([4]);
});

test("where something else has the name nothing is saved, until another folder is chosen", async () => {
  const { saver } = backendOf("desk,there-something-else").backend;
  if (saver === null) throw new Error("there is one at a computer");
  await expect(saver.start(3)).rejects.toMatchObject({ kind: "name-taken" });
  await saver.chooseFolder("Where to?");
  await saver.start(3);
  expect(await saver.state()).toMatchObject([{ id: 3, state: "waiting" }]);
});
