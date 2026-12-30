import { readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";

import type { Keeps } from "./backend/types";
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

describe("saving as MP3", () => {
  const { saving } = words;

  test("guesses in steps that do not change under the eye", () => {
    const minutes = (many: number) => saving.takesAbout(many * 60_000);
    expect([0.2, 4, 12, 36, 59, 75, 170, 250].map(minutes)).toEqual([
      "About 1 min",
      "About 4 min",
      "About 10 min",
      "About 35 min",
      "About 1 h",
      "About 1 h 20 min",
      "About 2 h 50 min",
      "About 4 h",
    ]);
    expect(saving.left(20_000)).toBe("Less than a minute left");
  });

  test("says how much room it takes in the size that people know", () => {
    expect(saving.lengthAndRoom(4_800_000, 57_600_000)).toBe("1 h 20 min, about 58 MB");
    expect(saving.lengthAndRoom(112_800_000, 1_353_600_000)).toBe("31 h 20 min, about 1.4 GB");
    expect(saving.lengthAndRoom(20_000, 240_000)).toBe("20 sec, about 1 MB");
  });

  test("names those who read what is replaced", () => {
    expect(saving.replaces(86, ["Emma"], [])).toMatch(/^The 86 files that are there are read by Emma\./);
    expect(saving.replaces(1, ["Emma"], [])).toMatch(/^The file that is there is read by Emma\. It is/);
    expect(saving.replaces(3, ["Emma", "George"], [])).toContain("read by Emma and George");
    expect(saving.replaces(3, [], [])).toBe(
      "3 files that are there say some words in an older way. They are made again.",
    );
    expect(saving.replaces(1, [], [])).toMatch(/^One file that is there says some words/);
  });

  test("names the set that what is replaced is from, where it is the same voice", () => {
    expect(saving.replaces(86, [], ["standard"])).toMatch(/^The 86 files that are there are from Standard\./);
    expect(saving.replaces(1, [], ["better"])).toMatch(/^The file that is there is from Standard in full detail\. It is/);
    expect(saving.replaces(3, ["Emma"], ["standard"])).toContain("are read by Emma.");
  });
});

describe("how well this computer keeps up with a set of voices", () => {
  const says = (normal: Keeps, double: Keeps, measured: boolean): string =>
    words.quality.keepsUp({ normal, double, measured });

  test("is said as it was measured, and with less certainty where it is an estimate", () => {
    expect(says("well", "well", true)).toBe("This computer keeps up with it well, also at 2×.");
    expect(says("well", "well", false)).toBe("This computer should keep up with it well, also at 2×.");
    expect(says("just", "just", true)).toMatch(/^This computer only just keeps up with it\./);
    expect(says("just", "just", false)).toMatch(/^This computer may only just keep up with it\./);
    expect(says("not", "not", true)).toMatch(/^This computer is too slow for it\./);
    expect(says("not", "not", false)).toMatch(/^This computer is probably too slow for it\./);
  });

  test("says so where it is another matter at twice the speed", () => {
    expect(says("well", "not", true)).toBe("This computer keeps up with it at normal speed, but not at 2×.");
    expect(says("well", "just", false)).toBe(
      "This computer should keep up with it at normal speed, but only just at 2×.",
    );
  });
});

describe("where something is from", () => {
  const from = words.library.from;

  test("a site by its name, a file by its kind and who wrote it", () => {
    expect(from({ kind: "web", source: "seriouseats.com", author: "Someone" })).toBe("seriouseats.com");
    expect(from({ kind: "epub", source: "mm.epub", author: "George Eliot" })).toBe("EPUB, George Eliot");
    expect(from({ kind: "pdf", source: "lease.pdf", author: null })).toBe("PDF");
    expect(from({ kind: "pasted", source: null, author: null })).toBe("Pasted text");
  });

  test("the short story is from the app", () => {
    expect(from({ kind: "text", source: "Read Aloud", author: null })).toBe("Read Aloud");
    expect(from({ kind: "text", source: "notes.txt", author: null })).toBe("Text");
  });
});

describe("what stays and what goes out", () => {
  test("is said in Settings as docs/privacy.md says it", () => {
    const quoted = readFileSync("docs/privacy.md", "utf8")
      .split("\n")
      .filter((line) => line.startsWith(">"))
      .map((line) => line.slice(1).trim())
      .join(" ")
      .split("  ");
    expect(quoted).toEqual([words.settings.stays, words.settings.goesOnline]);
  });
});

describe("problems", () => {
  test("every kind has words, and none of them says how the app is made", () => {
    const kinds = [
      ...(["offline", "interrupted", "no-space", "damaged", "no-speakers", "other"] as const),
      ...(["library-newer", "library-damaged", "unknown-file", "copy-protected"] as const),
      ...(["pictures-only", "no-article", "page-unreachable", "no-words"] as const),
      ...(["password", "too-large", "computer-gone", "needs-tap"] as const),
      ...(["folder-gone", "folder-locked", "name-taken"] as const),
    ];
    for (const kind of kinds) {
      const said = words.problem(kind, 99_000_000);
      expect(said).toMatch(/^[A-Z].*\.$/);
      expect(said).not.toMatch(/model|inference|gpu|error/i);
    }
  });

  test("of the library as a whole say what may be lost, not what it is about the voices", () => {
    expect(words.library.problem("no-space")).not.toContain("voices");
    expect(words.library.problem("other")).toContain("may be gone");
    expect(words.library.problem("library-newer")).toBe(words.problem("library-newer", null));
  });

  test("never say how a phone is reached in words that mean nothing to a person", () => {
    const { phones, phone } = words;
    const all = JSON.stringify([phones, phone, words.problem("computer-gone", null)]);
    expect(all).not.toMatch(/server|token|port\b|\bIP\b|HTTP|browser tab|localhost|firewall/i);
  });

  test("of saving as MP3 say what is in the way there, and nothing about the voices", () => {
    expect(words.saving.problem("no-space", "Book")).not.toContain("voices");
    expect(words.saving.problem("name-taken", "Book")).toContain("“Book”");
    expect(words.saving.problem("other", "Book")).toBe("It couldn’t be saved.");
    expect(JSON.stringify(words.saving)).not.toMatch(/export|encod|model|bitrate/i);
  });

  test("a full disk names the space needed, when that is known", () => {
    expect(words.problem("no-space", 99_000_000)).toContain("(99 MB needed)");
    expect(words.problem("no-space", null)).not.toContain("MB");
  });
});
