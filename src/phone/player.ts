/**
 * The player of a phone: the page plays, and the computer only makes the sound.
 *
 * It goes by what phones allow with the screen off. There is one audio element, ever: the one
 * that a tap has started may go on to the next file by itself, another one may not. The next
 * file is given to it and started in the very moment the last one ends, whether or not the
 * computer has it ready: a request that waits is not cut off, and one that is refused may be
 * asked over and over. Which sentence is heard follows from how far the element is, and from
 * the times that come with every piece.
 */
import { observable } from "../backend/observable";
import { toProblem } from "../backend/problem";
import type {
  Document,
  Place,
  Playback,
  Problem,
  Reading,
  SleepChoice,
  SleepTimer,
  Spoken,
} from "../backend/types";
import type { HeardElsewhere } from "./news";
import { lastParagraph, nextParagraph, pieceAt, whereabouts } from "./pieces";
import type { Piece, Times } from "./pieces";
import { countdown } from "./sleep";
import type { Countdown } from "./sleep";

export type AudioElement = Pick<
  HTMLAudioElement,
  "src" | "currentTime" | "volume" | "ended" | "play" | "pause" | "load" | "addEventListener"
>;

/** What the computer does for the player. */
export type Computer = {
  open: (id: number) => Promise<Document>;
  /** In the voice and at the speed that are chosen now. */
  pieces: (id: number) => Promise<Piece[]>;
  /** Comes when the piece has been spoken. */
  times: (piece: string) => Promise<Times>;
  /** Keeps the place in the library. */
  heard: (heard: HeardElsewhere) => Promise<void>;
};

const START: Place = { chapter: 0, sentence: 0 };
/** Between two files there is always a moment without sound. Only a longer one is a wait. */
const WAIT_SHOWS_AFTER_MS = 500;
/** The screens move the word by their own clock. So far it may be off. */
const DRIFT_MS = 250;
const TIMES_KEPT = 8;

/** The document that is open, with its pieces once they are known. */
type Open = { id: number; title: string; pieces: Piece[] | null };

/** What the audio element has. */
type Loaded = {
  index: number;
  piece: Piece;
  /** The sentence that its sound begins with, counted in the piece. */
  first: number;
  times: Times | null;
};

export function createPlayer(sound: AudioElement, computer: Computer) {
  const reading = observable<Reading | null>(null);
  const playback = observable<Playback>({ state: "idle", ...START });
  const sample = observable<string | null>(null);
  const sleepTimer = observable<SleepTimer>({ choice: "off", minutesLeft: null });

  let open: Open | null = null;
  let loaded: Loaded | null = null;
  /** The listener wants the text read. */
  let wanted = false;
  /** Something of the text sounds at this moment. */
  let flowing = false;
  /** The sentence that is heard, counted in its piece. Null until one has begun. */
  let hearing: number | null = null;
  /** Where to carry on. */
  let place = START;
  /** The place that the library has by now. Undefined when the last one did not get there. */
  let kept: Place | null | undefined;
  /** The voice whose sample the element has. */
  let sampling: string | null = null;
  let sleep: Countdown | null = null;
  /** Something was tried anew, and nothing has sounded since. */
  let triedAnew = false;
  /** Counts what makes an answer that is still on its way one that nobody waits for. */
  let turn = 0;
  let nextLook: ReturnType<typeof setTimeout> | undefined;
  let waitShows: ReturnType<typeof setTimeout> | undefined;
  /** When the last message was, and how far in its sentence the voice was then. */
  let toldAt = 0;
  let toldMs = 0;
  const times = new Map<string, Promise<Times>>();

  // ---------------------------------------------------------------- what is said about it

  /** Says which chapter it is in before it says anything about a sentence of it. */
  function say(now: Playback): void {
    if (open !== null && "chapter" in now) {
      const { id, title } = open;
      if (now.chapter !== reading.get()?.chapter) reading.set({ id, title, chapter: now.chapter });
    }
    playback.set(now);
  }

  function keep(at: Place | null): void {
    if (open === null || same(at, kept)) return;
    kept = at;
    computer.heard({ id: open.id, place: at }).catch(() => {
      // Nobody asked for it, and the next sentence is a next try; so is `follow`.
      if (kept === at) kept = undefined;
    });
  }

  function fail(problem: Problem): void {
    stop();
    say({ state: "failed", ...place, problem });
  }

  // ---------------------------------------------------------------- the audio element

  /** Nothing of the text sounds any more, and what the element has is not carried on with. */
  function stop(): void {
    wanted = false;
    turn += 1;
    unload();
    sound.pause();
  }

  function unload(): void {
    if (hearing !== null) sleep?.sentenceLeft(positionMs());
    clearTimeout(nextLook);
    clearTimeout(waitShows);
    loaded = null;
    hearing = null;
    flowing = false;
  }

  /** Gives the element a piece, from its sentence `first` on, and starts it. */
  function load(piece: Piece, index: number, first: number): void {
    clearTimeout(nextLook);
    const mine: Loaded = { index, piece, first, times: null };
    loaded = mine;
    hearing = null;
    flowing = false;
    sound.src = first === 0 ? `/audio/${piece.id}` : `/audio/${piece.id}?first=${first}`;
    start();
    timesOf(piece.id).then(
      (answer) => {
        if (loaded !== mine) return;
        mine.times = answer;
        look();
        // Asked for only now: the computer makes first what is asked for first.
        const next = open?.pieces?.[index + 1];
        if (next !== undefined) timesOf(next.id).catch(() => undefined);
      },
      (error: unknown) => loaded === mine && tryAnew(toProblem(error)),
    );
  }

  /** To be called straight from a tap or from the end of the last file, and never later. */
  function start(): void {
    const mine = loaded;
    sound.play().catch((error: unknown) => {
      if (loaded !== mine || !wanted) return;
      // Of the others the element tells itself, or something else was given to it meanwhile.
      if (error instanceof Error && error.name === "NotAllowedError") {
        fail({ kind: "needs-tap", detail: error.message });
      }
    });
  }

  function timesOf(piece: string): Promise<Times> {
    const known = times.get(piece);
    if (known !== undefined) return known;
    const asked = computer.times(piece);
    times.set(piece, asked);
    asked.catch(() => times.get(piece) === asked && times.delete(piece));
    const [oldest] = times.keys();
    if (times.size > TIMES_KEPT && oldest !== undefined) times.delete(oldest);
    return asked;
  }

  // ---------------------------------------------------------------- going to a place

  /** Reads from `to`. A place that the document does not have is not gone to. */
  function go(to: Place): void {
    if (open === null) return;
    const { pieces } = open;
    const index = pieces === null ? -1 : pieceAt(pieces, to);
    const piece = pieces?.[index];
    if (pieces !== null && piece === undefined) return;
    unload();
    turn += 1;
    wanted = true;
    place = to;
    if (piece !== undefined) {
      load(piece, index, to.sentence - piece.first);
      say({ state: "preparing", ...place });
      return;
    }
    sound.pause();
    say({ state: "preparing", ...place });
    const mine = turn;
    fetchPieces().then(
      () => {
        if (turn !== mine) return;
        go(to);
        // Unless it asks once more, since the names have changed meanwhile.
        if (loaded === null && open?.pieces !== null) fail({ kind: "other", detail: "there is no such sentence" });
      },
      (error: unknown) => turn === mine && fail(toProblem(error)),
    );
  }

  let fetching: Promise<void> | null = null;
  /** Counts the times that `refresh` has asked, or that what it asked for is wanted no more. */
  let refreshes = 0;

  function fetchPieces(): Promise<void> {
    if (fetching !== null) return fetching;
    const mine = open;
    if (mine === null) return Promise.resolve();
    const asked: Promise<void> = computer.pieces(mine.id).then((pieces) => {
      if (fetching === asked) mine.pieces = pieces;
    });
    fetching = asked;
    const done = (): void => {
      if (fetching === asked) fetching = null;
    };
    asked.then(done, done);
    return asked;
  }

  /** What was made is not what is wanted any more. */
  function forgetPieces(): void {
    if (open !== null) open.pieces = null;
    fetching = null;
    refreshes += 1;
    times.clear();
  }

  /**
   * The names of the pieces are good until the app on the computer is closed, and a phone may
   * well be older than that. So whatever fails is asked for once more, from the beginning.
   */
  function tryAnew(problem: Problem): void {
    if (!wanted) return;
    if (triedAnew || problem.kind === "computer-gone") return fail(problem);
    triedAnew = true;
    forgetPieces();
    go(place);
  }

  // ---------------------------------------------------------------- where the voice is

  /** How far into the sentence that is heard. */
  function positionMs(): number {
    const heard = hearing === null ? undefined : loaded?.times?.sentences[hearing];
    if (heard === undefined) return 0;
    return Math.max(0, Math.min(pieceMs() - heard.startMs, heard.durationMs));
  }

  /** How far into its piece the element is. It may have only the end of it. */
  function pieceMs(): number {
    const from = loaded?.times?.sentences[loaded.first]?.startMs ?? 0;
    return from + sound.currentTime * 1000;
  }

  /** Brings what is said up to what is heard. */
  function look(): void {
    if (!wanted || !flowing || loaded === null || loaded.times === null) return;
    if (!passTo(loaded, loaded.times, pieceMs())) return;
    fade();
    clearTimeout(nextLook);
    const heard = loaded.times.sentences[hearing ?? 0];
    if (heard === undefined) return;
    const position = positionMs();
    const expected = toldMs + (performance.now() - toldAt);
    if (playback.get().state !== "playing" || Math.abs(expected - position) > DRIFT_MS) tell();
    nextLook = setTimeout(look, Math.max(20, heard.durationMs - position + 10));
  }

  /**
   * Goes on over every sentence that has ended by `at`, and says so of each: whoever follows
   * the voice follows it by these messages. False when the reading fell asleep on the way.
   */
  function passTo({ piece, first }: Loaded, { sentences }: Times, at: number): boolean {
    if (hearing === null) begin(piece, first, sentences);
    while (hearing !== null && hearing + 1 < piece.count) {
      const heard = sentences[hearing];
      if (heard === undefined || at < heard.startMs + heard.durationMs) break;
      sleep?.sentenceEnded(heard.durationMs);
      const next = { chapter: piece.chapter, sentence: piece.first + hearing + 1 };
      if (sleep?.isDue(false)) {
        fallAsleep(next);
        return false;
      }
      begin(piece, hearing + 1, sentences);
    }
    return true;
  }

  /** A sentence begins to be heard. */
  function begin(piece: Piece, sentence: number, sentences: Times["sentences"]): void {
    hearing = sentence;
    triedAnew = false;
    // One that has no sound is passed over without a word.
    if (sentences[sentence]?.durationMs === 0 && sentence + 1 < piece.count) return;
    place = { chapter: piece.chapter, sentence: piece.first + sentence };
    tell();
    keep(place);
  }

  function tell(): void {
    toldAt = performance.now();
    toldMs = positionMs();
    say({ state: "playing", ...spoken() });
  }

  function spoken(): Spoken {
    const heard = hearing === null ? undefined : loaded?.times?.sentences[hearing];
    if (heard === undefined) return { ...place, positionMs: 0, durationMs: 0, words: [] };
    const { durationMs, words } = heard;
    return { ...place, positionMs: positionMs(), durationMs, words };
  }

  /** The element has come to the end of a piece. */
  function ended(): void {
    if (!wanted || loaded === null || open === null || open.pieces === null) return;
    const { index, piece, times: known } = loaded;
    if (known !== null) {
      if (!passTo(loaded, known, Infinity)) return;
      sleep?.sentenceEnded(known.sentences[hearing ?? 0]?.durationMs ?? 0);
    }
    hearing = null;
    const next = open.pieces[index + 1];
    if (next === undefined) return finish();
    const { chapter } = next;
    if (sleep?.isDue(chapter !== piece.chapter)) return fallAsleep({ chapter, sentence: next.first });
    place = { chapter, sentence: next.first };
    load(next, index + 1, 0);
    waitSoon();
  }

  /** Says that it is being waited for, if it still is in a moment. */
  function waitSoon(): void {
    clearTimeout(waitShows);
    waitShows = setTimeout(() => {
      if (wanted && !flowing) say({ state: "preparing", ...place });
    }, WAIT_SHOWS_AFTER_MS);
  }

  function finish(): void {
    stop();
    place = START;
    say({ state: "finished" });
    keep(null);
    if (sleep !== null && !sleep.outlastsTheText()) setSleepTimer("off");
  }

  // ---------------------------------------------------------------- the sleep timer

  function setSleepTimer(choice: SleepChoice): void {
    sleep = choice === "off" ? null : countdown(choice, positionMs());
    sleepTimer.set(sleep?.timer(positionMs()) ?? { choice: "off", minutesLeft: null });
    fade();
  }

  /** Tells of another minute, and makes the voice as loud as it is to be. */
  function fade(): void {
    const position = positionMs();
    const timer = sleep?.timer(position);
    if (timer !== undefined && timer.minutesLeft !== sleepTimer.get().minutesLeft) sleepTimer.set(timer);
    // An iPhone leaves it as it is: there only its own buttons change how loud it is.
    const volume = sampling === null ? (sleep?.volume(position) ?? 1) : 1;
    if (sound.volume !== volume) sound.volume = volume;
  }

  /** The timer has done its work: a pause at the sentence that comes next. */
  function fallAsleep(next: Place): void {
    setSleepTimer("off");
    hearing = null;
    stop();
    place = next;
    say({ state: "paused", ...spoken() });
    keep(place);
  }

  // ---------------------------------------------------------------- what is asked of it

  function pause(): void {
    if (!wanted) return;
    look();
    // It may just have fallen asleep.
    if (!wanted) return;
    const paused = spoken();
    if (flowing && hearing !== null) {
      // The element keeps what it has, and goes on from there.
      wanted = false;
      flowing = false;
      turn += 1;
      clearTimeout(nextLook);
      sound.pause();
    } else {
      stop();
    }
    say({ state: "paused", ...paused });
    keep(place);
  }

  function play(to?: Place): void {
    if (open === null || (to === undefined && wanted)) return;
    stopSample();
    const now = playback.get();
    if (to !== undefined) return go(to);
    if (now.state === "paused" && loaded !== null) {
      wanted = true;
      start();
      waitSoon();
      return;
    }
    go(now.state === "finished" ? START : place);
  }

  function stopSample(): void {
    if (sampling === null) return;
    sampling = null;
    sound.pause();
    sample.set(null);
  }

  async function playSample(voice: string): Promise<void> {
    pause();
    unload();
    stopSample();
    sampling = voice;
    fade();
    sound.src = `/sample/${voice}`;
    try {
      await sound.play();
    } catch (error) {
      // Another one was chosen, or the text goes on.
      if (sampling !== voice) return;
      sampling = null;
      const refused = error instanceof Error && error.name === "NotAllowedError";
      throw { kind: refused ? "needs-tap" : "other", detail: String(error) } satisfies Problem;
    }
    if (sampling === voice) sample.set(voice);
  }

  /** The voice or the speed is another one: the sentence that is heard is said again. */
  function speakAnew(): void {
    const { state } = playback.get();
    const goesOn = wanted;
    unload();
    forgetPieces();
    if (goesOn) return go(place);
    if (state === "paused") say({ state: "paused", ...spoken() });
    getReady();
  }

  /**
   * Some words are said otherwise now. The pieces that have such a word in them have other names
   * then, and are had anew; if the one that is heard is one of them, its sentence is said again.
   */
  function sayWordsAnew(): void {
    refresh(true);
  }

  /**
   * The voices speak in another quality; or the line was cut, and any of that may have happened
   * meanwhile. What is heard now goes on to the end of its piece, and then the next one is played
   * as it is said now, in the same moment as ever.
   */
  function catchUp(): void {
    refresh(false);
  }

  /** Has the names of the pieces as they are now. They are always cut in the same places. */
  function refresh(saysHeardAnew: boolean): void {
    const mine = open;
    if (mine === null) return;
    const before = mine.pieces;
    if (before === null) {
      if (fetching === null) return;
      // The answer that is on its way may still have the old names: whoever waits for it asks again.
      fetching = null;
      if (!wanted) getReady();
      return;
    }
    const asked = (refreshes += 1);
    computer.pieces(mine.id).then(
      (pieces) => {
        // Meanwhile another voice was chosen, or another document opened, or it was asked again.
        if (open !== mine || asked !== refreshes || pieces.length !== before.length) return;
        mine.pieces = pieces;
        const current = loaded?.index ?? pieceAt(before, place);
        if (saysHeardAnew && pieces[current]?.id !== before[current]?.id) return speakAnew();
        // Made ready before its turn comes: a phone with its screen off does not wait for long.
        const next = pieces[loaded === null ? current : current + 1];
        if (next !== undefined) timesOf(next.id).catch(() => undefined);
      },
      // A name that is good no more is noticed when it is asked for, and there are new ones then.
      () => undefined,
    );
  }

  /** Has the computer make the piece that Play would begin with. */
  function getReady(): void {
    const mine = open;
    fetchPieces()
      .then(() => {
        const pieces = mine?.pieces ?? [];
        const piece = pieces[pieceAt(pieces, place)];
        return open === mine && piece !== undefined ? timesOf(piece.id) : undefined;
      })
      // Whoever presses Play is told.
      .catch(() => undefined);
  }

  let opening = 0;

  async function openDocument(id: number): Promise<Document> {
    pause();
    unload();
    const mine = (opening += 1);
    const document = await computer.open(id);
    if (mine !== opening) return document;
    const { title, chapter, sentence } = document;
    stop();
    forgetPieces();
    open = { id, title, pieces: null };
    place = { chapter, sentence };
    kept = place;
    reading.set({ id, title, chapter });
    say({ state: "idle", ...place });
    getReady();
    return document;
  }

  /** For when the document was removed. */
  function close(id: number): void {
    if (open?.id !== id) return;
    stop();
    open = null;
    place = START;
    reading.set(null);
    say({ state: "idle", ...START });
  }

  function rename(id: number, title: string): void {
    const now = reading.get();
    if (open?.id !== id || now === null || title === open.title) return;
    open.title = title;
    reading.set({ ...now, title });
  }

  /**
   * The library has another place for a document: somebody has listened to it elsewhere. If it
   * is read here too, or was, and the computer has not heard of that yet, this one counts.
   */
  function follow({ id, place: at }: HeardElsewhere): void {
    if (open?.id !== id || wanted || same(at, kept)) return;
    const finished = playback.get().state === "finished";
    if (kept === undefined) return keep(finished ? null : place);
    unload();
    kept = at;
    place = at ?? START;
    say(at === null ? { state: "finished" } : { state: "idle", ...at });
  }

  /** A paragraph on, or back to the start of this one, or of the one before. */
  function step(by: "back" | "forward"): void {
    const pieces = open?.pieces;
    if (pieces === null || pieces === undefined) return;
    const to = by === "back" ? lastParagraph(pieces, place) : nextParagraph(pieces, place);
    if (to !== null) play(to);
    else if (by === "back") play(START);
  }

  // ---------------------------------------------------------------- what the element tells

  sound.addEventListener("playing", () => {
    if (!wanted || loaded === null) return;
    flowing = true;
    clearTimeout(waitShows);
    look();
  });
  sound.addEventListener("timeupdate", look);
  sound.addEventListener("waiting", () => {
    if (!wanted || !flowing) return;
    flowing = false;
    waitSoon();
  });
  sound.addEventListener("ended", () => {
    if (sampling !== null) stopSample();
    else ended();
  });
  sound.addEventListener("error", () => {
    if (sampling !== null) stopSample();
    else if (loaded !== null) tryAnew({ kind: "other", detail: "the sound could not be played" });
  });
  sound.addEventListener("pause", () => {
    // Not by us, and not at an end: a call came in, or the headphones were pulled out.
    if (wanted && flowing && !sound.ended) pause();
  });

  return {
    reading,
    playback: {
      get: (): Playback => {
        const now = playback.get();
        return now.state === "playing" ? { ...now, positionMs: positionMs() } : now;
      },
      onChange: playback.onChange,
    },
    sample,
    sleepTimer,
    open: openDocument,
    close,
    rename,
    follow,
    play,
    pause,
    step,
    playSample,
    stopSample,
    setSleepTimer,
    speakAnew,
    sayWordsAnew,
    catchUp,
    /** Where the listener is in the whole document, at normal speed. */
    whereabouts: () => whereabouts(open?.pieces ?? [], place),
    /**
     * To be called straight from the first tap on the page, whatever was tapped. The element
     * may play from then on, also when the sound is given to it only after an answer has come.
     */
    unlock: (): void => {
      if (loaded === null && sampling === null) sound.load();
    },
  };
}

export type Player = ReturnType<typeof createPlayer>;

function same(one: Place | null, other: Place | null | undefined): boolean {
  if (one === null || other === null || other === undefined) return one === other;
  return one.chapter === other.chapter && one.sentence === other.sentence;
}
