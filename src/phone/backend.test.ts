// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { Entry, Library, Playback, Setup } from "../backend/types";
import { createLine } from "./ask";
import { createPhoneBackend } from "./backend";
import { createNews } from "./news";
import { document as opened, FakeAudio, PIECES, settle, timesOf } from "./testing";

beforeEach(() => localStorage.clear());
afterEach(() => void vi.useRealTimers());

const entry = (id: number, title: string): Entry => ({
  id,
  title,
  kind: "pasted",
  source: null,
  author: null,
  addedAt: 0,
  state: "ready",
  estimatedMs: 7000,
  progress: { state: "not-started" },
});
const library = (...entries: Entry[]): Library => ({ entries, lastOpened: null, problem: null });

/** Server-sent events, sent by the test. */
class FakeSource extends EventTarget {
  readonly CLOSED = 2;
  readyState = 0;
  tell(name: string, value: unknown): void {
    this.dispatchEvent(new MessageEvent(name, { data: JSON.stringify(value) }));
  }
  close(): void {
    this.readyState = 2;
    this.dispatchEvent(new Event("error"));
  }
}

/** What the lock screen was told, and its buttons. */
function lockScreen() {
  const buttons = new Map<string, () => void>();
  vi.stubGlobal(
    "MediaMetadata",
    class {
      readonly about: object;
      constructor(about: object) {
        this.about = about;
      }
    },
  );
  const session = {
    metadata: null as { about: object } | null,
    playbackState: "none",
    setActionHandler: (name: string, press: () => void) => {
      if (name === "nexttrack") throw new TypeError("an older phone");
      buttons.set(name, press);
    },
    setPositionState: vi.fn(),
  };
  return { session, buttons };
}

async function phone(answers: Record<string, unknown> = {}) {
  const all: Record<string, unknown> = {
    voice: "af_heart",
    speed: 1,
    setup: { state: "ready" },
    open: opened(1),
    pieces: PIECES,
    piece: timesOf(3),
    library: library(entry(1, "Document 1")),
    heard: null,
    ...answers,
  };
  const asked: [string, unknown][] = [];
  const send = vi.fn(async (...[to, init]: Parameters<typeof fetch>) => {
    const command = String(to).replace("/api/", "");
    const sent: unknown = typeof init?.body === "string" ? JSON.parse(init.body) : init?.body;
    asked.push([command, sent]);
    const answer = all[command];
    if (answer instanceof Response) return answer.clone();
    if (answer instanceof Error) throw answer;
    if (typeof answer === "function") return Response.json((answer as (sent: unknown) => unknown)(sent));
    return Response.json(answer ?? null);
  });
  const sources: FakeSource[] = [];
  const open = (): EventSource => {
    const source = new FakeSource();
    sources.push(source);
    return source as unknown as EventSource;
  };
  const onLost = vi.fn();
  const line = createLine(onLost, send);
  const isWelcome = vi.fn(async () => true);
  const sound = new FakeAudio();
  const screen = lockScreen();
  const backend = await createPhoneBackend({
    line,
    news: createNews(isWelcome, open),
    sound,
    appName: "Read Aloud",
    lockScreen: screen.session as unknown as MediaSession,
  });
  return { backend, asked, all, send, sources, onLost, isWelcome, sound, ...screen };
}

test("the library is the computer's, and each call is the command of the contract", async () => {
  const { backend, asked } = await phone({ add_text: entry(2, "Hello"), add_link: entry(3, "L") });
  asked.length = 0;
  await backend.library();
  await backend.addText("Hello.");
  await backend.addText("Hello.", "A title");
  await backend.addLink("https://example.org/a");
  await backend.view(7, 0);
  await backend.retry(7);
  expect(asked).toEqual([
    ["library", {}],
    ["add_text", { text: "Hello." }],
    ["add_text", { text: "Hello.", title: "A title" }],
    ["add_link", { url: "https://example.org/a" }],
    ["view", { id: 7, chapter: 0 }],
    ["retry", { id: 7 }],
  ]);
  expect(backend.phones).toBeNull();
  expect(backend.updates).toBeNull();
});

test("another voice quality at the computer is taken up, also when the phone was not told", async () => {
  const { backend, asked, all, sources } = await phone({ view: opened(1) });
  await backend.open(1);
  await settle();
  asked.length = 0;
  all["pieces"] = PIECES.map((piece) => ({ ...piece, id: `${piece.id}2` }));
  sources[0]?.tell("quality", null);
  await settle();
  expect(asked).toEqual([
    ["voice", { chosen: [] }],
    ["pieces", { id: 1, voice: "af_heart", speed: 1 }],
    ["piece", { piece: "a2" }],
  ]);
  asked.length = 0;
  // It was chosen while the line was cut. When it is there again it begins with this.
  all["pieces"] = PIECES.map((piece) => ({ ...piece, id: `${piece.id}3` }));
  sources[0]?.tell("setup", { state: "ready" });
  await settle();
  expect(asked).toContainEqual(["piece", { piece: "a3" }]);
  // It is not chosen on a phone.
  expect(backend.quality).toBeNull();
});

test("with another set of voices another one reads, by what was chosen here, and the lists are told", async () => {
  const { backend, asked, all, sources } = await phone({ view: opened(1), voice: "bm_george" });
  const told = vi.fn();
  backend.onVoices(told);
  await backend.open(1);
  await backend.setVoice("af_bella");
  await backend.setVoice("bf_emma");
  await settle();
  asked.length = 0;
  // The computer knows its voices, and says which of them it is.
  all["voice"] = "ph_edwin";
  sources[0]?.tell("quality", null);
  await settle();
  expect(asked[0]).toEqual(["voice", { chosen: ["bf_emma", "af_bella"] }]);
  expect(asked[1]).toEqual(["pieces", { id: 1, voice: "ph_edwin", speed: 1 }]);
  expect(told).toHaveBeenCalledOnce();
  expect(await backend.voice()).toBe("ph_edwin");

  // It was not chosen here: on the way back it is Emma again, and at the next opening of the page.
  all["voice"] = "bf_emma";
  sources[0]?.tell("quality", null);
  await settle();
  expect(asked).toContainEqual(["voice", { chosen: ["bf_emma", "af_bella"] }]);
  const again = await phone({ voice: "bf_emma" });
  expect(again.asked[0]).toEqual(["voice", { chosen: ["bf_emma", "af_bella"] }]);
});

test("a voice that was chosen in an older version of the page is still the one", async () => {
  localStorage.setItem("read-aloud.voice", "bm_lewis");
  const { asked } = await phone();
  expect(asked[0]).toEqual(["voice", { chosen: ["bm_lewis"] }]);
});

test("a file goes as its bytes with its name in a header, and one too large not at all", async () => {
  const { backend, send } = await phone({ add_file: entry(2, "Café") });
  await backend.addFile("Café.txt", new Uint8Array([1, 2]));
  const [to, init] = send.mock.calls.at(-1) ?? [];
  expect(to).toBe("/api/add_file");
  expect(init?.headers).toEqual({ "Content-Type": "application/octet-stream", name: "Caf%C3%A9.txt" });
  const calls = send.mock.calls.length;
  const large = { length: 257 * 1024 * 1024 } as Uint8Array;
  await expect(backend.addFile("scan.pdf", large)).rejects.toMatchObject({ kind: "too-large" });
  expect(send.mock.calls.length).toBe(calls);
});

test("a refusal is the computer's reason, and no answer is a computer that has gone", async () => {
  const refusal = Response.json({ kind: "no-words", detail: "none" }, { status: 422 });
  const { backend, onLost, all } = await phone({ add_text: refusal, add_story: new TypeError("Load failed") });
  await expect(backend.addText("?!")).rejects.toEqual({ kind: "no-words", detail: "none" });
  await expect(backend.addStory()).rejects.toMatchObject({ kind: "computer-gone" });
  expect(onLost).not.toHaveBeenCalled();
  all["library"] = new Response(null, { status: 401 });
  await expect(backend.library()).rejects.toMatchObject({ kind: "other" });
  expect(onLost).toHaveBeenCalledOnce();
});

test("a file that was broken off on the way says why, where a small question can tell", async () => {
  const cut = new TypeError("Load failed");
  const file = new Uint8Array(3);
  // What the phone sees is always the same. The small question makes the difference.
  const out = await phone({ add_file: cut, setup: new Response(null, { status: 401 }) });
  await expect(out.backend.addFile("a.pdf", file)).rejects.toMatchObject({ kind: "other" });
  expect(out.onLost).toHaveBeenCalledOnce();

  const gone = await phone({ add_file: cut, setup: cut });
  await expect(gone.backend.addFile("a.pdf", file)).rejects.toMatchObject({ kind: "computer-gone" });
  expect(gone.onLost).not.toHaveBeenCalled();

  const there = await phone({ add_file: cut, add_text: cut });
  await expect(there.backend.addFile("a.pdf", file)).rejects.toMatchObject({
    kind: "other",
    detail: "add_file was broken off (Load failed), and the computer is there (200)",
  });
  await expect(there.backend.addText("Hello.")).rejects.toMatchObject({ kind: "other" });

  // Nothing small is asked about a second time.
  const small = await phone({ library: cut });
  small.asked.length = 0;
  await expect(small.backend.library()).rejects.toMatchObject({ kind: "computer-gone" });
  expect(small.asked.map(([command]) => command)).toEqual(["library"]);
});

test("a refusal that has no reason with it is still told apart", async () => {
  const empty = (status: number) => new Response(null, { status });
  const { backend, onLost, all } = await phone({ add_file: empty(413) });
  const add = () => backend.addFile("a.pdf", new Uint8Array(3));
  await expect(add()).rejects.toMatchObject({ kind: "too-large" });
  all["add_file"] = empty(403);
  await expect(add()).rejects.toMatchObject({ kind: "other", detail: "add_file was answered with 403" });
  expect(onLost).not.toHaveBeenCalled();
  all["add_file"] = empty(401);
  await expect(add()).rejects.toMatchObject({ kind: "other" });
  expect(onLost).toHaveBeenCalledOnce();
});

test("a text that is too large is not sent, counted as it would be sent", async () => {
  const { backend, send } = await phone({ add_text: entry(2, "Long") });
  const calls = send.mock.calls.length;
  // Three bytes each, and in a string one character.
  await expect(backend.addText("\u20ac".repeat(14_000_000))).rejects.toMatchObject({ kind: "too-large" });
  expect(send.mock.calls.length).toBe(calls);
  await backend.addText("a".repeat(14_000_000));
  expect(send.mock.calls.length).toBe(calls + 1);
});

test("voice and speed are the computer's until one is chosen here, and are kept here", async () => {
  const voice = ({ chosen }: { chosen: string[] }): string => chosen[0] ?? "bf_emma";
  const first = await phone({ voice, speed: 1.5 });
  expect([await first.backend.voice(), await first.backend.speed()]).toEqual(["bf_emma", 1.5]);
  await first.backend.setVoice("bm_george");
  await first.backend.setSpeed(2);
  expect(first.asked.map(([command]) => command)).not.toContain("set_voice");
  await first.backend.open(1);
  await settle();
  expect(first.asked).toContainEqual(["pieces", { id: 1, voice: "bm_george", speed: 2 }]);
  const again = await phone({ voice, speed: 1.5 });
  expect([await again.backend.voice(), await again.backend.speed()]).toEqual(["bm_george", 2]);
});

test("what the computer tells is passed on, and begins anew when the line was cut", async () => {
  vi.useFakeTimers();
  const { backend, sources, isWelcome } = await phone();
  const told: (Library | Setup)[] = [];
  backend.onLibrary((now) => told.push(now));
  backend.onSetup((now) => told.push(now));
  sources[0]?.tell("setup", { state: "ready" });
  sources[0]?.tell("library", library());
  expect(told).toEqual([{ state: "ready" }, library()]);
  sources[0]?.close();
  await vi.advanceTimersByTimeAsync(3000);
  expect(sources.length).toBe(2);
  isWelcome.mockResolvedValue(false);
  sources[1]?.close();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(sources.length, "a phone that is not wanted does not go on asking").toBe(2);
});

test("a document that was removed at the computer is not read on, and an old message does no harm", async () => {
  const { backend, sources, all, sound } = await phone();
  await backend.open(1);
  await settle();
  await backend.play();
  await settle();
  sound.sounds();
  // Sent before the document was added, and here after it was opened.
  sources[0]?.tell("library", library());
  await vi.waitFor(async () => expect((await backend.playback()).state).toBe("playing"));
  await settle();
  sources[0]?.tell("library", library(entry(1, "Another name")));
  expect((await backend.reading())?.title).toBe("Another name");
  all["library"] = library();
  sources[0]?.tell("library", library());
  await vi.waitFor(async () => expect(await backend.reading()).toBeNull());
  expect(sound.paused).toBe(true);
});

test("when words are said otherwise the pieces are asked for anew", async () => {
  const { backend, sources, asked } = await phone();
  await backend.open(1);
  await settle();
  asked.length = 0;
  sources[0]?.tell("words", null);
  await settle();
  expect(asked).toContainEqual(["pieces", { id: 1, voice: "af_heart", speed: 1 }]);
  expect(backend.ownWords, "the list is the computer's").toBeNull();
});

test("the place that somebody has come to elsewhere is where it carries on", async () => {
  const { backend, sources } = await phone();
  await backend.open(1);
  const told: Playback[] = [];
  backend.onPlayback((now) => told.push(now));
  sources[0]?.tell("heard", { id: 1, place: { chapter: 1, sentence: 1 } });
  expect(told).toEqual([{ state: "idle", chapter: 1, sentence: 1 }]);
});

test("after the phone has slept it goes to where somebody has come meanwhile", async () => {
  const { backend, sources, all } = await phone();
  await backend.open(1);
  all["view"] = opened(1, { chapter: 1, sentence: 0 });
  sources[0]?.tell("setup", { state: "ready" });
  await vi.waitFor(async () =>
    expect(await backend.playback()).toEqual({ state: "idle", chapter: 1, sentence: 0 }),
  );
  sources[0]?.tell("heard", { id: 1, place: null });
  all["view"] = opened(1);
  sources[0]?.tell("setup", { state: "ready" });
  await settle();
  expect((await backend.playback()).state).toBe("finished");
});

test("the lock screen has the title and the buttons, as far as the phone knows them", async () => {
  const { backend, session, buttons, sound } = await phone();
  await backend.open(1);
  await settle();
  expect(session.metadata?.about).toEqual({ title: "Document 1", artist: "Read Aloud" });
  expect([...buttons.keys()]).toEqual(["play", "pause", "previoustrack"]);
  buttons.get("play")?.();
  await settle();
  sound.sounds();
  sound.at(1500);
  expect(session.playbackState).toBe("playing");
  expect(session.setPositionState).toHaveBeenLastCalledWith({ duration: 7, position: 1, playbackRate: 1 });
  buttons.get("previoustrack")?.();
  expect(sound.src).toBe("/audio/a");
  buttons.get("pause")?.();
  expect(session.playbackState).toBe("paused");
  await backend.remove(1);
  expect([session.metadata, session.playbackState]).toEqual([null, "none"]);
});

test("the first tap on the page frees the sound", async () => {
  const { sound } = await phone();
  document.body.click();
  document.body.click();
  expect(sound.loads).toBe(1);
});
