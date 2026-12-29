import { describe, expect, test } from "vitest";

import { words } from "./words";

describe("sizes", () => {
  test("are megabytes of a million bytes, rounded", () => {
    expect(words.welcome.firstStep(98_600_000)).toBe(
      "Sets up the voices first: 99 MB, about a minute.",
    );
    expect(words.setup.progress(38_400_000, 99_000_000)).toBe(
      "Getting the voices ready: 38 of 99 MB",
    );
  });
});

describe("almost ready", () => {
  test("counts while there is something to download, and not while the voices are opened", () => {
    expect(words.setup.almostReady(80_000_000, 99_000_000)).toBe("Almost ready: 80 of 99 MB");
    expect(words.setup.almostReady(99_000_000, 99_000_000)).toBe("Almost ready…");
  });
});

describe("times", () => {
  test("so far", () => {
    expect(words.player.timeSoFar(0)).toBe("0:00");
    expect(words.player.timeSoFar(130_000)).toBe("2:10");
    expect(words.player.timeSoFar(3_725_000)).toBe("1:02:05");
  });

  test("left, rounded up so that it never says 0 while the voice speaks", () => {
    expect(words.player.timeLeft(230_000)).toBe("3 min 50 left");
    expect(words.player.timeLeft(125_000)).toBe("2 min 05 left");
    expect(words.player.timeLeft(359_200)).toBe("6 min left");
    expect(words.player.timeLeft(300)).toBe("1 sec left");
    expect(words.player.timeLeft(4_800_000)).toBe("1 h 20 min left");
  });

  test("of a whole text", () => {
    expect(words.player.length(42_000)).toBe("42 sec");
    expect(words.player.length(8_400)).toBe("9 sec");
    expect(words.player.timeLeft(8_400)).toBe("9 sec left");
    expect(words.player.length(59_500)).toBe("1 min");
    expect(words.player.length(100_000)).toBe("2 min");
    expect(words.player.length(4_800_000)).toBe("1 h 20 min");
  });
});

describe("problems", () => {
  test("every kind has words, and none of them says how the app is made", () => {
    const kinds = [
      ...(["offline", "interrupted", "no-space", "damaged", "no-speakers", "other"] as const),
      ...(["library-newer", "library-damaged", "unknown-file", "copy-protected"] as const),
      ...(["pictures-only", "no-article", "page-unreachable", "no-words"] as const),
      ...(["password", "too-large"] as const),
    ];
    for (const kind of kinds) {
      const said = words.problem(kind, 99_000_000);
      expect(said).toMatch(/^[A-Z].*\.$/);
      expect(said).not.toMatch(/model|inference|gpu|error/i);
    }
  });

  test("a full disk names the space needed, when that is known", () => {
    expect(words.problem("no-space", 99_000_000)).toContain("(99 MB needed)");
    expect(words.problem("no-space", null)).not.toContain("MB");
  });
});
