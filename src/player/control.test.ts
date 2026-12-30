import { describe, expect, test } from "vitest";

import { hear } from "../backend/heard";
import type { Playback, Problem, Setup } from "../backend/types";
import { announcement, controlFor } from "./control";

const ready: Setup = { state: "ready" };
const problem: Problem = { kind: "no-speakers", detail: "" };
const at = (sentence: number) => ({ chapter: 0, sentence });
const idle: Playback = { state: "idle", ...at(0) };
const spoken = { ...at(2), positionMs: 0, durationMs: 1000, words: [] };
const control = (setup: Setup, playback: Playback) => controlFor(setup, hear(undefined, playback, 0));

describe("the large button", () => {
  test("waits for the voices, whatever the playback says", () => {
    const setup: Setup = { state: "downloading", doneBytes: 80, totalBytes: 99 };
    expect(control(setup, idle)).toEqual({ kind: "waiting", doneBytes: 80, totalBytes: 99 });
  });

  test("tries the download again after it failed", () => {
    const setup: Setup = { state: "failed", problem, doneBytes: 1, totalBytes: 99 };
    expect(control(setup, idle).kind).toBe("retry-setup");
  });

  test("plays, pauses and tries the sentence again", () => {
    expect(control(ready, idle).kind).toBe("play");
    expect(control(ready, { state: "paused", ...spoken }).kind).toBe("play");
    expect(control(ready, { state: "playing", ...spoken }).kind).toBe("pause");
    expect(control(ready, { state: "preparing", ...at(2) }).kind).toBe("preparing");
    expect(control(ready, { state: "finished" }).kind).toBe("again");
    expect(control(ready, { state: "failed", ...at(2), problem })).toEqual({
      kind: "retry-play",
      problem,
      sentence: 2,
    });
  });
});

describe("what a screen reader is told", () => {
  const said = (setup: Setup, playback: Playback): string =>
    announcement(control(setup, playback), playback.state);

  test("the state, in the words of the flows", () => {
    expect(said(ready, idle)).toBe("Ready to play");
    expect(said(ready, { state: "playing", ...spoken })).toBe("Playing");
    expect(said(ready, { state: "paused", ...spoken })).toBe("Paused");
    expect(said(ready, { state: "preparing", ...at(0) })).toBe("Getting ready…");
    expect(said(ready, { state: "finished" })).toBe("The end.");
    expect(said(ready, { state: "failed", ...at(0), problem })).toBe(
      "No speakers or headphones were found.",
    );
  });

  test("the same for every sentence, so that it is said once", () => {
    const next = { ...spoken, sentence: 3 };
    expect(said(ready, { state: "playing", ...next })).toBe(said(ready, { state: "playing", ...spoken }));
  });

  test("nothing while the megabytes count up", () => {
    const setup: Setup = { state: "downloading", doneBytes: 80, totalBytes: 99 };
    expect(said(setup, idle)).toBe("");
  });
});
