import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type { Playback } from "../backend/types";
import { PIECES, settle, stage, timesOf } from "./testing";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const place = (sentence: number, chapter = 0) => ({ chapter, sentence });

/** State and place, in short. */
function short(playback: Playback): string {
  return "chapter" in playback
    ? `${playback.state} ${playback.chapter}.${playback.sentence}`
    : playback.state;
}

function follow({ player }: ReturnType<typeof stage>): string[] {
  const told: string[] = [];
  player.playback.onChange((playback) => told.push(short(playback)));
  player.reading.onChange((reading) => told.push(`chapter ${reading?.chapter ?? "none"}`));
  return told;
}

describe("playing", () => {
  test("goes from file to file in one element, each started in the moment the last one ends", async () => {
    const here = stage();
    const told = follow(here);
    await here.listen();
    expect(here.sound.given).toEqual(["/audio/a"]);
    here.sound.at(1000);
    here.sound.at(2100);
    const calls = here.sound.play.mock.calls.length;
    here.sound.end();
    // Nothing was waited for in between: a phone with its screen off allows only this.
    expect(here.sound.given).toEqual(["/audio/a", "/audio/b"]);
    expect(here.sound.play.mock.calls.length).toBe(calls + 1);
    await settle();
    here.sound.sounds();
    here.sound.at(1500);
    here.sound.end();
    await settle();
    here.sound.sounds();
    here.sound.at(1500);
    here.sound.end();
    expect(here.sound.given).toEqual(["/audio/a", "/audio/b", "/audio/c"]);
    expect(told).toEqual([
      "chapter 0",
      "idle 0.0",
      "preparing 0.0",
      "playing 0.0",
      "playing 0.1",
      "playing 0.2",
      "playing 0.3",
      "playing 0.4",
      "chapter 1",
      "playing 1.0",
      "playing 1.1",
      "finished",
    ]);
  });

  test("marks the words by the times that come with the piece", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1250);
    const now = here.player.playback.get();
    expect(now).toEqual({
      state: "playing",
      ...place(1),
      positionMs: 250,
      durationMs: 1000,
      words: [{ start: 0, end: 3, startMs: 100, endMs: 1000 }],
    });
  });

  test("notices the next sentence also when the element says nothing of it", async () => {
    const here = stage();
    await here.listen();
    here.sound.currentTime = 1.02;
    vi.advanceTimersByTime(1020);
    expect(short(here.player.playback.get())).toBe("playing 0.1");
  });

  test("says nothing is heard until the sound and its times are both here", async () => {
    const here = stage();
    here.hold("a");
    await here.player.open(1);
    await settle();
    here.player.play();
    expect(here.sound.given).toEqual(["/audio/a"]);
    here.sound.sounds();
    here.sound.at(300);
    expect(short(here.player.playback.get())).toBe("preparing 0.0");
    await here.make("a");
    expect(here.player.playback.get()).toMatchObject({ state: "playing", positionMs: 300 });
  });

  test("asks for the next piece before it is needed, and not before this one is there", async () => {
    const here = stage();
    here.hold("a");
    await here.player.open(1);
    here.player.play();
    await settle();
    expect(here.computer.times.mock.calls).toEqual([["a"]]);
    await here.make("a");
    expect(here.computer.times.mock.calls).toEqual([["a"], ["b"]]);
  });

  test("a wait between two files shows only when it is a long one", async () => {
    const here = stage();
    const told = follow(here);
    await here.listen();
    here.sound.end();
    await settle();
    vi.advanceTimersByTime(300);
    expect(told.at(-1)).toBe("playing 0.2");
    vi.advanceTimersByTime(300);
    expect(told.at(-1)).toBe("preparing 0.3");
    here.sound.sounds();
    expect(told.at(-1)).toBe("playing 0.3");
  });

  test("passes over a sentence that has no sound", async () => {
    const here = stage();
    here.computer.times.mockResolvedValueOnce(timesOf(3, [1000, 0, 1000]));
    const told = follow(here);
    await here.listen();
    here.sound.at(1100);
    expect(told.at(-1)).toBe("playing 0.2");
    expect(told).not.toContain("playing 0.1");
  });
});

describe("going to a place", () => {
  test("begins with a file that begins with that sentence", async () => {
    const here = stage();
    await here.listen();
    here.player.play(place(2));
    expect(here.sound.given.at(-1)).toBe("/audio/a?first=2");
    await settle();
    here.sound.sounds();
    here.sound.at(400);
    expect(here.player.playback.get()).toMatchObject({ ...place(2), positionMs: 400 });
    here.player.play(place(1, 1));
    expect(here.sound.given.at(-1)).toBe("/audio/c?first=1");
    expect(here.player.reading.get()?.chapter).toBe(1);
  });

  test("a place that is not there is not gone to", async () => {
    const here = stage();
    await here.listen();
    here.player.play(place(9));
    expect(here.sound.given).toEqual(["/audio/a"]);
    expect(short(here.player.playback.get())).toBe("playing 0.0");
  });

  test("by paragraphs, for the buttons on the lock screen", async () => {
    const here = stage();
    await here.listen();
    here.player.step("forward");
    expect(here.sound.given.at(-1)).toBe("/audio/a?first=1");
    here.player.play(place(0, 1));
    here.player.step("back");
    expect(here.sound.given.at(-1)).toBe("/audio/b?first=1");
    here.player.play(place(1, 1));
    const given = here.sound.given.length;
    here.player.step("forward");
    expect(here.sound.given.length).toBe(given);
  });
});

describe("pausing", () => {
  test("keeps the place inside the sentence, and goes on from there with the same file", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1300);
    here.player.pause();
    expect(here.player.playback.get()).toMatchObject({ state: "paused", ...place(1), positionMs: 300 });
    expect(here.sound.paused).toBe(true);
    await settle();
    here.player.play();
    here.sound.sounds();
    expect(here.player.playback.get()).toMatchObject({ state: "playing", ...place(1), positionMs: 300 });
    expect(here.sound.given).toEqual(["/audio/a"]);
  });

  test("while it waits, and it does not begin when the sound comes after all", async () => {
    const here = stage();
    here.hold("a");
    await here.player.open(1);
    await settle();
    here.player.play();
    here.player.pause();
    expect(here.player.playback.get()).toMatchObject({ state: "paused", ...place(0), durationMs: 0 });
    await here.make("a");
    here.sound.sounds();
    expect(short(here.player.playback.get())).toBe("paused 0.0");
    here.player.play();
    expect(here.sound.given).toEqual(["/audio/a", "/audio/a"]);
  });

  test("by the phone itself, when a call comes in", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1300);
    here.sound.tell("pause");
    expect(short(here.player.playback.get())).toBe("paused 0.1");
  });
});

describe("when the phone or the computer does not go along", () => {
  test("a play that is refused asks for a tap, and the tap carries on there", async () => {
    const here = stage();
    await here.listen();
    here.sound.refuses = true;
    here.sound.end();
    await settle();
    expect(here.player.playback.get()).toMatchObject({
      state: "failed",
      ...place(3),
      problem: { kind: "needs-tap" },
    });
    here.player.play(place(3));
    await settle();
    here.sound.sounds();
    expect(short(here.player.playback.get())).toBe("playing 0.3");
  });

  test("names of pieces that are good no more are asked for anew, once", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1200);
    here.computer.pieces.mockResolvedValue(PIECES.map((piece) => ({ ...piece, id: `${piece.id}2` })));
    here.sound.tell("error");
    await settle();
    expect(here.sound.given.at(-1)).toBe("/audio/a2?first=1");
    here.sound.tell("error");
    await settle();
    expect(here.player.playback.get()).toMatchObject({ state: "failed", problem: { kind: "other" } });
  });

  test("a computer that has gone is said to have gone", async () => {
    const here = stage();
    await here.listen();
    here.computer.pieces.mockRejectedValue({ kind: "computer-gone", detail: "no answer" });
    here.sound.tell("error");
    await settle();
    expect(here.player.playback.get()).toMatchObject({ state: "failed", problem: { kind: "computer-gone" } });
  });

  test("a piece that nobody could speak says why", async () => {
    const here = stage();
    here.computer.times.mockRejectedValue({ kind: "other", detail: "the model failed" });
    await here.listen();
    await settle();
    expect(here.player.playback.get()).toMatchObject({
      state: "failed",
      ...place(0),
      problem: { detail: "the model failed" },
    });
  });
});

describe("the place in the library", () => {
  test("is kept with every sentence, on a pause, and at the end", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1100);
    here.sound.at(1400);
    here.player.pause();
    expect(here.computer.heard.mock.calls).toEqual([[{ id: 1, place: place(1) }]]);
    here.player.play(place(1, 1));
    await settle();
    here.sound.sounds();
    here.sound.end();
    expect(here.computer.heard.mock.calls.slice(1)).toEqual([
      [{ id: 1, place: place(1, 1) }],
      [{ id: 1, place: null }],
    ]);
  });

  test("moves on when somebody has listened elsewhere, but not while it is read here", async () => {
    const here = stage();
    await here.listen();
    here.player.follow({ id: 1, place: place(1, 1) });
    expect(short(here.player.playback.get())).toBe("playing 0.0");
    here.player.pause();
    here.player.follow({ id: 2, place: place(1, 1) });
    expect(short(here.player.playback.get())).toBe("paused 0.0");
    here.player.follow({ id: 1, place: place(1, 1) });
    expect(short(here.player.playback.get())).toBe("idle 1.1");
    here.player.play();
    expect(here.sound.given.at(-1)).toBe("/audio/c?first=1");
    here.player.pause();
    here.player.follow({ id: 1, place: null });
    expect(here.player.playback.get().state).toBe("finished");
    here.player.play();
    expect(here.sound.given.at(-1)).toBe("/audio/a");
  });

  test("that did not get to the computer is sent again, and not given up for an older one", async () => {
    const here = stage();
    await here.listen();
    here.computer.heard.mockRejectedValueOnce({ kind: "computer-gone", detail: "out of the house" });
    here.sound.at(1100);
    here.player.pause();
    await settle();
    here.player.follow({ id: 1, place: place(0) });
    expect(short(here.player.playback.get())).toBe("paused 0.1");
    expect(here.computer.heard.mock.calls.at(-1)).toEqual([{ id: 1, place: place(1) }]);
    here.player.follow({ id: 1, place: place(0) });
    expect(short(here.player.playback.get())).toBe("idle 0.0");
  });

  test("is where a document opens, and what is asked for last stays open", async () => {
    const here = stage();
    here.place.current = place(4);
    const first = here.player.open(1);
    const second = here.player.open(2);
    await Promise.all([first, second]);
    expect(here.player.reading.get()).toEqual({ id: 2, title: "Document 2", chapter: 0 });
    expect(short(here.player.playback.get())).toBe("idle 0.4");
    await settle();
    expect(here.computer.times.mock.calls).toEqual([["b"]]);
  });

  test("a document that was removed is not read on", async () => {
    const here = stage();
    await here.listen();
    here.player.close(2);
    expect(here.player.playback.get().state).toBe("playing");
    here.player.close(1);
    expect(here.sound.paused).toBe(true);
    expect(here.player.reading.get()).toBeNull();
    expect(short(here.player.playback.get())).toBe("idle 0.0");
  });
});

describe("a word that is said otherwise", () => {
  const withAnother = (...others: string[]) =>
    PIECES.map((piece) => (others.includes(piece.id) ? { ...piece, id: `${piece.id}-win` } : piece));

  test("in the piece that is heard has the sentence said again", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1500);
    here.computer.pieces.mockResolvedValue(withAnother("a", "c"));
    here.player.sayWordsAnew();
    await settle();
    expect(here.sound.given.at(-1)).toBe("/audio/a-win?first=1");
  });

  test("in a later piece is said so when its turn comes, and nothing is heard twice", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1500);
    here.computer.pieces.mockResolvedValue(withAnother("b"));
    here.player.sayWordsAnew();
    await settle();
    expect(here.sound.given).toEqual(["/audio/a"]);
    here.sound.end();
    expect(here.sound.given).toEqual(["/audio/a", "/audio/b-win"]);
  });

  test("while the phone slept does not break off what is heard", async () => {
    const here = stage();
    await here.listen();
    here.computer.pieces.mockResolvedValue(withAnother("a", "b"));
    here.player.catchUp();
    await settle();
    expect(here.sound.given).toEqual(["/audio/a"]);
    here.sound.end();
    expect(here.sound.given.at(-1)).toBe("/audio/b-win");
  });

  test("before anything was opened, or without an answer, changes nothing", async () => {
    const here = stage();
    here.player.sayWordsAnew();
    expect(here.computer.pieces).not.toHaveBeenCalled();
    await here.listen();
    here.computer.pieces.mockRejectedValue({ kind: "computer-gone", detail: "" });
    here.player.sayWordsAnew();
    await settle();
    expect(short(here.player.playback.get())).toBe("playing 0.0");
  });
});

describe("another voice or speed", () => {
  test("says the sentence again that is heard", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1500);
    here.computer.pieces.mockResolvedValue(PIECES.map((piece) => ({ ...piece, id: `${piece.id}-emma` })));
    here.player.speakAnew();
    expect(short(here.player.playback.get())).toBe("preparing 0.1");
    await settle();
    expect(here.sound.given.at(-1)).toBe("/audio/a-emma?first=1");
    here.sound.sounds();
    expect(short(here.player.playback.get())).toBe("playing 0.1");
  });

  test("while it is paused, is there when it goes on", async () => {
    const here = stage();
    await here.listen();
    here.sound.at(1500);
    here.player.pause();
    here.player.speakAnew();
    expect(here.player.playback.get()).toMatchObject({ state: "paused", ...place(1), positionMs: 0 });
    await settle();
    here.player.play();
    expect(here.sound.given.at(-1)).toBe("/audio/a?first=1");
  });
});

describe("a sample", () => {
  test("pauses the reading, and the reading stops it", async () => {
    const here = stage();
    const heard: (string | null)[] = [];
    here.player.sample.onChange((voice) => heard.push(voice));
    await here.listen();
    here.sound.at(1500);
    await here.player.playSample("bf_emma");
    expect(here.sound.src).toBe("/sample/bf_emma");
    expect(short(here.player.playback.get())).toBe("paused 0.1");
    here.sound.end();
    expect(short(here.player.playback.get())).toBe("paused 0.1");
    await here.player.playSample("bm_george");
    here.player.play();
    expect(heard).toEqual(["bf_emma", null, "bm_george", null]);
    expect(here.sound.src).toBe("/audio/a?first=1");
  });

  test("that is refused says so", async () => {
    const here = stage();
    here.sound.refuses = true;
    await expect(here.player.playSample("bf_emma")).rejects.toMatchObject({ kind: "needs-tap" });
    expect(here.player.sample.get()).toBeNull();
  });
});

describe("another voice quality, chosen at the computer", () => {
  const NEW = PIECES.map((piece) => ({ ...piece, id: `${piece.id}2` }));

  test("lets the piece that is heard end, and goes on with the next of the new ones", async () => {
    const here = stage();
    const told = follow(here);
    await here.listen();
    here.sound.at(1000);
    here.computer.pieces.mockResolvedValue(NEW);
    here.player.catchUp();
    await settle();
    expect(here.sound.given).toEqual(["/audio/a"]);
    expect(here.computer.times).toHaveBeenLastCalledWith("b2");
    here.sound.end();
    // In the moment the last one ends, as always: a phone with its screen off allows only this.
    expect(here.sound.given).toEqual(["/audio/a", "/audio/b2"]);
    expect(told).not.toContain("preparing 0.3");
  });

  test("changes nothing that is seen while it is paused, and is heard on Play from another place", async () => {
    const here = stage();
    await here.listen();
    here.player.pause();
    here.computer.pieces.mockResolvedValue(NEW);
    here.player.catchUp();
    await settle();
    expect(short(here.player.playback.get())).toBe("paused 0.0");
    here.player.play(place(3));
    expect(here.sound.src).toBe("/audio/b2");
  });

  test("is waited for by whoever has pressed Play before the first pieces came", async () => {
    const here = stage();
    let answer: (pieces: typeof PIECES) => void = () => undefined;
    here.computer.pieces.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    here.computer.pieces.mockResolvedValue(NEW);
    await here.player.open(1);
    here.player.play();
    here.player.catchUp();
    answer(PIECES);
    await settle();
    expect(here.sound.given).toEqual(["/audio/a2"]);
  });

  test("and then a word, while the first answer is on its way: the last answer counts", async () => {
    const here = stage();
    await here.listen();
    let answer: (pieces: typeof PIECES) => void = () => undefined;
    here.computer.pieces.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    here.player.catchUp();
    here.computer.pieces.mockResolvedValue(PIECES.map((piece) => ({ ...piece, id: `${piece.id}3` })));
    here.player.catchUp();
    await settle();
    answer(NEW);
    await settle();
    here.sound.end();
    expect(here.sound.given).toEqual(["/audio/a", "/audio/b3"]);
  });

  test("is nothing to a phone on which nothing is open", async () => {
    const here = stage();
    here.player.catchUp();
    await settle();
    expect(here.computer.pieces).not.toHaveBeenCalled();
  });
});

describe("the sleep timer", () => {
  /** Plays a piece whose sentences last so many minutes each. */
  async function listenTo(minutes: readonly number[]) {
    const here = stage();
    here.computer.times.mockResolvedValue(timesOf(3, minutes.map((one) => one * 60_000)));
    await here.listen();
    return here;
  }
  const MINUTE = 60_000;

  test("counts what is played, and pauses where a sentence ends", async () => {
    const here = await listenTo([10, 10, 10]);
    here.player.setSleepTimer(15);
    here.sound.at(4 * MINUTE + 1);
    expect(here.player.sleepTimer.get()).toEqual({ choice: 15, minutesLeft: 11 });
    here.player.pause();
    vi.advanceTimersByTime(60 * MINUTE);
    expect(here.player.sleepTimer.get().minutesLeft).toBe(11);
    here.player.play();
    here.sound.sounds();
    here.sound.at(14.5 * MINUTE);
    expect(here.player.sleepTimer.get().minutesLeft).toBe(1);
    expect(here.sound.volume).toBeCloseTo(10 ** (-15 / 20));
    here.sound.at(19 * MINUTE);
    expect(short(here.player.playback.get())).toBe("playing 0.1");
    here.sound.at(20 * MINUTE);
    expect(here.player.playback.get()).toMatchObject({ state: "paused", ...place(2), durationMs: 0 });
    expect(here.player.sleepTimer.get()).toEqual({ choice: "off", minutesLeft: null });
    expect([here.sound.volume, here.sound.paused]).toEqual([1, true]);
    here.player.play();
    expect(here.sound.src).toBe("/audio/a?first=2");
  });

  test("pauses where the chapter ends, and not where a piece does", async () => {
    const here = stage();
    await here.listen();
    here.player.setSleepTimer("end-of-chapter");
    here.sound.end();
    await settle();
    here.sound.sounds();
    expect(short(here.player.playback.get())).toBe("playing 0.3");
    here.sound.end();
    expect(short(here.player.playback.get())).toBe("paused 1.0");
    expect(here.sound.given).toEqual(["/audio/a", "/audio/b"]);
    expect(here.player.sleepTimer.get().choice).toBe("off");
  });
});

test("the first tap frees the element, and a later one leaves alone what it has", async () => {
  const here = stage();
  here.player.unlock();
  expect(here.sound.loads).toBe(1);
  await here.listen();
  here.player.unlock();
  expect(here.sound.loads).toBe(1);
});
