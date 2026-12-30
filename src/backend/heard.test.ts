import { describe, expect, test } from "vitest";

import { ask, currentSentence, hear, positionAt } from "./heard";
import type { Heard } from "./heard";
import type { Place, Playback } from "./types";

/** A sentence of the first chapter. */
const at = (sentence: number): Place => ({ chapter: 0, sentence });
const IDLE: Playback = { state: "idle", ...at(0) };

const spoken = (sentence: number, durationMs = 1000, positionMs = 0) => ({
  ...at(sentence),
  durationMs,
  positionMs,
  words: [],
});
const playing = (...args: Parameters<typeof spoken>): Playback => ({
  state: "playing",
  ...spoken(...args),
});

/** What is known after these messages, one after the other. */
function after(...messages: Playback[]): Heard {
  return messages.reduce<Heard | undefined>((heard, playback) => hear(heard, playback, 0), undefined)
    ?? hear(undefined, IDLE, 0);
}

describe("falling behind", () => {
  test("is preparing the sentence after the one that was playing", () => {
    expect(after(playing(3), { state: "preparing", ...at(4) }).behind).toBe(true);
  });

  test("is not a start, and not a jump", () => {
    expect(after(IDLE, { state: "preparing", ...at(0) }).behind).toBe(false);
    expect(after(playing(3), { state: "preparing", ...at(9) }).behind).toBe(false);
    expect(after(playing(3), { state: "preparing", ...at(3) }).behind).toBe(false);
  });

  test("is not a step to the next sentence that the person asked for", () => {
    const asked = ask(after(playing(3)), at(4));
    expect(hear(asked, { state: "preparing", ...at(4) }, 0).behind).toBe(false);
  });

  test("is preparing the next chapter after the last sentence of this one, but not going back", () => {
    const next = { state: "preparing", chapter: 1, sentence: 0 } as const;
    expect(after(playing(3), next).behind).toBe(true);
    expect(after(playing(3), { ...next, sentence: 5 }).behind).toBe(false);
    const second: Playback = { state: "playing", ...spoken(3), chapter: 1 };
    expect(after(second, { state: "preparing", ...at(0) }).behind).toBe(false);
  });

  test("lasts while the same sentence is being prepared", () => {
    const preparing = { state: "preparing", ...at(4) } as const;
    expect(after(playing(3), preparing, preparing).behind).toBe(true);
    expect(after(playing(3), preparing, playing(4)).behind).toBe(false);
  });
});

describe("the sentence asked for", () => {
  test("is kept over messages about others, until it is there", () => {
    const asked = ask(after(playing(3)), at(7));
    const meanwhile = hear(asked, playing(4), 0);
    expect(meanwhile.asked).toEqual(at(7));
    expect(hear(meanwhile, { state: "preparing", ...at(7) }, 0).asked).toBeNull();
  });

  test("is dropped when playing fails, wherever that is", () => {
    const problem = { kind: "other", detail: "" } as const;
    const asked = ask(after(playing(3)), at(7));
    expect(hear(asked, { state: "failed", ...at(3), problem }, 0).asked).toBeNull();
  });
});

describe("real durations", () => {
  test("are kept for every sentence that was spoken", () => {
    const heard = after(IDLE, playing(0, 1200), playing(1, 800), { state: "finished" });
    expect([...heard.durations]).toEqual([
      [0, 1200],
      [1, 800],
    ]);
  });

  test("are guesses until all of a sentence is there, and then what it really took", () => {
    const heard = after(IDLE, playing(0, 5000), playing(0, 4600, 1900));
    expect([...heard.durations]).toEqual([[0, 4600]]);
    expect(positionAt(heard, 1000)).toBe(2900);
  });

  test("are not taken from a sentence paused before it was ready", () => {
    const heard = after(IDLE, { state: "paused", ...spoken(2, 0) });
    expect(heard.durations.size).toBe(0);
  });

  test("are those of the chapter the voice is in", () => {
    const next: Playback = { state: "playing", ...spoken(0, 700), chapter: 1 };
    const heard = after(IDLE, playing(0, 1200), playing(1, 800), next);
    expect(heard.chapter).toBe(1);
    expect([...heard.durations]).toEqual([[0, 700]]);
    const end = hear(heard, { state: "finished" }, 0);
    expect([end.chapter, end.durations.size]).toEqual([1, 1]);
  });

  test("are forgotten when another document is opened", () => {
    expect(after(IDLE, playing(0, 1200), IDLE).durations.size).toBe(0);
  });

  test("stay the same object while nothing is learned, so that nothing is worked out again", () => {
    const first = after(IDLE, playing(0, 1200));
    expect(hear(first, { state: "paused", ...spoken(0, 1200, 400) }, 5).durations).toBe(
      first.durations,
    );
  });
});

describe("the position", () => {
  test("goes on by the clock while playing, and not past the end", () => {
    const heard = hear(undefined, playing(0, 1000, 200), 5000);
    expect(positionAt(heard, 5000)).toBe(200);
    expect(positionAt(heard, 5300)).toBe(500);
    expect(positionAt(heard, 9000)).toBe(1000);
    expect(positionAt(heard, 4000)).toBe(200);
  });

  test("stands still while paused, and is the start while preparing", () => {
    expect(positionAt(hear(undefined, { state: "paused", ...spoken(0, 1000, 200) }, 0), 900)).toBe(200);
    expect(positionAt(hear(undefined, { state: "preparing", ...at(3) }, 0), 900)).toBe(0);
  });
});

test("the marked sentence is where it would begin before anything is played, and none at the end", () => {
  expect(currentSentence({ state: "idle", ...at(2) })).toBe(2);
  expect(currentSentence(playing(4))).toBe(4);
  expect(currentSentence({ state: "preparing", ...at(5) })).toBe(5);
  expect(currentSentence({ state: "finished" })).toBeNull();
});
