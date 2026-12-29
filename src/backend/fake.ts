/**
 * A backend that makes everything up: for working on the screens in a browser, and for
 * tests. The address bar forces a state, and states can be combined with a comma:
 *
 * - `?fake=ready`       the voices are there already
 * - `?fake=slow`        a slow download, and sentences that take longer to prepare than to say
 * - `?fake=offline`     the download fails; so do `no-space`, `damaged`, `interrupted`, `other`
 * - `?fake=no-speakers` the voices are there, and nothing to play them through
 *
 * It follows the Rust side where the contract leaves room: a sentence paused before it was
 * ready has a length of 0 and no words.
 */
import { sayWords, splitText } from "./fakeText";
import type { Backend, Document, Playback, Problem, Setup, Spoken, Unsubscribe, Voice } from "./types";

export type FakeOptions = {
  ready: boolean;
  slow: boolean;
  noSpeakers: boolean;
  downloadFails: Exclude<Problem["kind"], "no-speakers"> | null;
};

const TOTAL_BYTES = 99_000_000;
const DOWNLOAD_TICK_MS = 100;

const VOICES: Voice[] = [
  { id: "af_heart", name: "Heart", accent: "american", speaker: "woman" },
  { id: "bf_emma", name: "Emma", accent: "british", speaker: "woman" },
  { id: "am_michael", name: "Michael", accent: "american", speaker: "man" },
  { id: "af_bella", name: "Bella", accent: "american", speaker: "woman" },
  { id: "bm_george", name: "George", accent: "british", speaker: "man" },
  { id: "af_nicole", name: "Nicole", accent: "american", speaker: "woman" },
];

export function fakeOptions(search: string): FakeOptions {
  const asked = new Set((new URLSearchParams(search).get("fake") ?? "").split(","));
  const failures = ["offline", "interrupted", "no-space", "damaged", "other"] as const;
  const noSpeakers = asked.has("no-speakers");
  return {
    ready: asked.has("ready") || noSpeakers,
    slow: asked.has("slow"),
    noSpeakers,
    downloadFails: failures.find((kind) => asked.has(kind)) ?? null,
  };
}

export function createFakeBackend(options: FakeOptions): Backend {
  const download = createDownload(options);
  const player = createPlayer(options);
  return {
    setup: async () => download.state(),
    startSetup: async () => download.start(),
    onSetup: download.onChange,

    voices: async () => (download.state().state === "ready" ? VOICES : []),
    voice: async () => player.voice(),
    setVoice: async (id) => player.setVoice(id),

    open: async (text) => player.open(splitText(text)),
    play: async (sentence) => player.play(sentence),
    pause: async () => player.pause(),
    playback: async () => player.state(),
    onPlayback: player.onChange,
  };
}

/** A state that says so when it changes. */
function observable<State>(initial: State) {
  let state = initial;
  const listeners = new Set<(state: State) => void>();
  return {
    get: () => state,
    set: (next: State): void => {
      state = next;
      for (const listener of listeners) listener(next);
    },
    onChange: (listener: (state: State) => void): Unsubscribe => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

function createDownload({ ready, slow, downloadFails }: FakeOptions) {
  const setup = observable<Setup>(
    ready ? { state: "ready" } : { state: "needed", totalBytes: TOTAL_BYTES },
  );
  const bytesPerTick = TOTAL_BYTES / (slow ? 600 : 60);
  // Offline there is nothing to fetch; the other failures come part-way.
  const failsAt = downloadFails === "offline" ? 0 : TOTAL_BYTES * 0.4;
  let timer: ReturnType<typeof setInterval> | undefined;

  function step(doneBytes: number): void {
    if (downloadFails !== null && doneBytes >= failsAt) {
      stop();
      const problem = { kind: downloadFails, detail: `made up: the download failed (${downloadFails})` };
      setup.set({ state: "failed", problem, doneBytes, totalBytes: TOTAL_BYTES });
    } else if (doneBytes >= TOTAL_BYTES) {
      stop();
      setup.set({ state: "ready" });
    } else {
      setup.set({ state: "downloading", doneBytes, totalBytes: TOTAL_BYTES });
    }
  }

  function stop(): void {
    clearInterval(timer);
    timer = undefined;
  }

  return {
    state: setup.get,
    onChange: setup.onChange,
    start: (): void => {
      const before = setup.get();
      if (before.state === "ready" || timer !== undefined) return;
      let doneBytes = before.state === "needed" ? 0 : before.doneBytes;
      setup.set({ state: "downloading", doneBytes, totalBytes: TOTAL_BYTES });
      timer = setInterval(() => step((doneBytes += bytesPerTick)), DOWNLOAD_TICK_MS);
    },
  };
}

function createPlayer({ slow, noSpeakers }: FakeOptions) {
  const playback = observable<Playback>({ state: "idle" });
  let document: Document = { title: "", sentences: [] };
  let voice = "af_heart";
  /** The one thing that happens next: a sentence is ready, or it has been said. */
  let next: ReturnType<typeof setTimeout> | undefined;
  /** When the sentence being said started, as if it had never been paused. */
  let startedAt = 0;

  function prepare(sentence: number): void {
    clearTimeout(next);
    playback.set({ state: "preparing", sentence });
    next = setTimeout(() => say(ready(sentence)), slow ? 2500 : 700);
  }

  function ready(sentence: number): Spoken {
    const text = document.sentences[sentence]?.text ?? "";
    return { sentence, positionMs: 0, ...sayWords(text) };
  }

  function say(spoken: Spoken): void {
    clearTimeout(next);
    startedAt = performance.now() - spoken.positionMs;
    playback.set({ state: "playing", ...spoken });
    next = setTimeout(() => goOnFrom(spoken.sentence + 1), spoken.durationMs - spoken.positionMs);
  }

  function goOnFrom(sentence: number): void {
    if (sentence >= document.sentences.length) playback.set({ state: "finished" });
    else if (slow) prepare(sentence);
    else say(ready(sentence));
  }

  function play(sentence?: number): void {
    const now = playback.get();
    if (sentence === undefined && (now.state === "playing" || now.state === "preparing")) return;
    const from = sentence ?? ("sentence" in now ? now.sentence : 0);
    if (from >= document.sentences.length) return;
    if (noSpeakers) {
      const problem = { kind: "no-speakers", detail: "made up: no output device" } as const;
      playback.set({ state: "failed", sentence: from, problem });
    } else if (sentence === undefined && now.state === "paused" && now.durationMs > 0) {
      const { state: _, ...spoken } = now;
      say(spoken);
    } else {
      prepare(from);
    }
  }

  function pause(): void {
    const now = playback.get();
    if (now.state === "playing") {
      clearTimeout(next);
      const { state: _, ...spoken } = now;
      const positionMs = Math.min(performance.now() - startedAt, spoken.durationMs);
      playback.set({ state: "paused", ...spoken, positionMs });
    } else if (now.state === "preparing") {
      clearTimeout(next);
      playback.set({ state: "paused", ...notReady(now.sentence) });
    }
  }

  function setVoice(id: string): void {
    if (id === voice) return;
    voice = id;
    const now = playback.get();
    if (now.state === "playing" || now.state === "preparing") prepare(now.sentence);
    else if (now.state === "paused") playback.set({ state: "paused", ...notReady(now.sentence) });
  }

  return {
    state: (): Playback => {
      const now = playback.get();
      return now.state === "playing" ? { ...now, positionMs: performance.now() - startedAt } : now;
    },
    onChange: playback.onChange,
    voice: () => voice,
    setVoice,
    open: (opened: Document): Document => {
      clearTimeout(next);
      document = opened;
      playback.set({ state: "idle" });
      return opened;
    },
    play,
    pause,
  };
}

function notReady(sentence: number): Spoken {
  return { sentence, positionMs: 0, durationMs: 0, words: [] };
}
