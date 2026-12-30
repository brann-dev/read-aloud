/** The player of the made-up backend: made-up words, by the computer's clock. */
import type { createLibrary } from "./fakeLibrary";
import { createSleepTimer } from "./fakeSleep";
import { observable } from "./observable";
import { sayWords } from "./fakeText";
import type {
  Document,
  Place,
  Playback,
  Problem,
  Reading,
  Sentence,
  Speed,
  Spoken,
} from "./types";

const SAMPLE_MS = 4000;

export type PlayerOptions = {
  slow: boolean;
  noSpeakers: boolean;
  /** After the first sentence it goes on only when it is told to. */
  wantsTap: boolean;
};

const NO_SPEAKERS: Problem = { kind: "no-speakers", detail: "made up: no output device" };
const NEEDS_TAP: Problem = { kind: "needs-tap", detail: "made up: play() was refused" };
const START: Place = { chapter: 0, sentence: 0 };

/** What the player needs of the library. */
type Shelf = Pick<
  ReturnType<typeof createLibrary>,
  "chapters" | "document" | "noteFinished" | "noteOpened" | "notePlace"
>;

export function createPlayer({ slow, noSpeakers, wantsTap }: PlayerOptions, library: Shelf) {
  let stops = wantsTap;
  const reading = observable<Reading | null>(null);
  const playback = observable<Playback>({ state: "idle", ...START });
  /** The voice whose sample sounds. */
  const sample = observable<string | null>(null);
  const sleep = createSleepTimer(() => playback.get().state === "playing");
  let sampleEnds: ReturnType<typeof setTimeout> | undefined;
  let chapters: readonly { sentences: readonly Sentence[] }[] = [];
  const voice = observable("af_heart");
  let speed: Speed = 1;
  /** The one thing that happens next: a sentence is ready, or the rest of it, or it has been said. */
  let next: ReturnType<typeof setTimeout> | undefined;
  /** When the sentence being said started, as if it had never been paused. */
  let startedAt = 0;

  function sentenceAt({ chapter, sentence }: Place): Sentence | undefined {
    return chapters[chapter]?.sentences[sentence];
  }

  /** Says which chapter it is in before it says anything about a sentence of it. */
  function say(now: Playback): void {
    const { id, title, chapter } = reading.get() ?? { id: 0, title: "", chapter: 0 };
    if ("chapter" in now && now.chapter !== chapter) reading.set({ id, title, chapter: now.chapter });
    playback.set(now);
    if (now.state === "playing" || now.state === "paused") {
      library.notePlace(id, { chapter: now.chapter, sentence: now.sentence });
    }
    if (now.state === "finished") library.noteFinished(id);
  }

  function prepare(place: Place): void {
    clearTimeout(next);
    say({ state: "preparing", ...only(place) });
    next = setTimeout(() => (slow ? speakByHalves(ready(place)) : speak(ready(place))), slow ? 2500 : 700);
  }

  function ready(place: Place): Spoken {
    return { ...only(place), positionMs: 0, ...sayWords(sentenceAt(place)?.text ?? "", speed) };
  }

  function speak(spoken: Spoken): void {
    clearTimeout(next);
    startedAt = performance.now() - spoken.positionMs;
    say({ state: "playing", ...spoken });
    next = setTimeout(() => goOnAfter(spoken), spoken.durationMs - spoken.positionMs);
  }

  /** Its first half, and the whole of it before that has been said. */
  function speakByHalves(whole: Spoken): void {
    const words = whole.words.slice(0, Math.ceil(whole.words.length / 2));
    const halfMs = words.at(-1)?.endMs ?? 0;
    speak({ ...whole, words, durationMs: 2 * halfMs });
    clearTimeout(next);
    next = setTimeout(() => speak({ ...whole, positionMs: performance.now() - startedAt }), halfMs / 2);
  }

  function goOnAfter({ chapter, sentence }: Place): void {
    let place: Place = { chapter, sentence: sentence + 1 };
    while (sentenceAt(place) === undefined && place.chapter < chapters.length) {
      place = { chapter: place.chapter + 1, sentence: 0 };
    }
    const atTheEnd = sentenceAt(place) === undefined;
    const sleeps = sleep.isDue(atTheEnd || place.chapter !== chapter);
    if (atTheEnd) say({ state: "finished" });
    else if (sleeps) say({ state: "paused", ...notReady(place) });
    else if (stops) {
      stops = false;
      say({ state: "failed", ...place, problem: NEEDS_TAP });
    }
    else if (slow) prepare(place);
    else speak(ready(place));
    if (sleeps) sleep.set("off");
  }

  function play(place?: Place): void {
    const now = playback.get();
    if (place === undefined && (now.state === "playing" || now.state === "preparing")) return;
    const from = place ?? (now.state === "finished" ? START : now);
    if (sentenceAt(from) === undefined) return;
    stopSample();
    if (noSpeakers) {
      say({ state: "failed", ...only(from), problem: NO_SPEAKERS });
    } else if (place === undefined && now.state === "paused" && now.durationMs > 0) {
      speak({ ...ready(now), positionMs: now.positionMs });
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
      say({ state: "paused", ...spoken, positionMs });
    } else if (now.state === "preparing") {
      clearTimeout(next);
      say({ state: "paused", ...notReady(now) });
    }
  }

  function playSample(id: string): void {
    pause();
    stopSample();
    if (noSpeakers) throw NO_SPEAKERS;
    sample.set(id);
    sampleEnds = setTimeout(stopSample, SAMPLE_MS);
  }

  function stopSample(): void {
    clearTimeout(sampleEnds);
    if (sample.get() !== null) sample.set(null);
  }

  /** With another voice or at another speed, the sentence is said again. */
  function speakAnew(): void {
    const now = playback.get();
    if (now.state === "playing" || now.state === "preparing") prepare(now);
    else if (now.state === "paused") say({ state: "paused", ...notReady(now) });
  }

  return {
    state: (): Playback => {
      const now = playback.get();
      return now.state === "playing" ? { ...now, positionMs: performance.now() - startedAt } : now;
    },
    onChange: playback.onChange,
    reading: reading.get,
    onReading: reading.onChange,
    voice: voice.get,
    setVoice: (id: string): void => {
      if (id === voice.get()) return;
      voice.set(id);
      speakAnew();
    },
    onVoice: voice.onChange,
    speakAnew,
    sample: playSample,
    stopSample,
    onSample: sample.onChange,
    speed: () => speed,
    setSpeed: (chosen: Speed): void => {
      if (chosen === speed) return;
      speed = chosen;
      speakAnew();
    },
    open: (id: number): Document => {
      const document = library.document(id);
      clearTimeout(next);
      chapters = library.chapters(id);
      library.noteOpened(id);
      reading.set({ id, title: document.title, chapter: document.chapter });
      playback.set({ state: "idle", ...only(document) });
      return document;
    },
    /** For when the document was removed. */
    close: (id: number): void => {
      if (reading.get()?.id !== id) return;
      clearTimeout(next);
      chapters = [];
      reading.set(null);
      playback.set({ state: "idle", ...START });
    },
    rename: (id: number, title: string): void => {
      const now = reading.get();
      if (now?.id === id && title.trim() !== "") reading.set({ ...now, title: title.trim() });
    },
    play,
    pause,
    sleep,
  };
}

/** The place alone, of something that has more to it. */
function only({ chapter, sentence }: Place): Place {
  return { chapter, sentence };
}

function notReady(place: Place): Spoken {
  return { ...only(place), positionMs: 0, durationMs: 0, words: [] };
}
