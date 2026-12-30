import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";

import { notices, textsOf } from "./notices.mjs";

const MIT = (who) => `MIT License\n\nCopyright (c) ${who}\n\nPermission is hereby granted, free of charge\n`;
let root;

/** A package as it lies on the disk, with these files in it. */
function made(name, licence, files) {
  const folder = join(root, name);
  mkdirSync(folder, { recursive: true });
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, file)), { recursive: true });
    writeFileSync(join(folder, file), text);
  }
  return { name, version: "1.0.0", licence, folder };
}

beforeEach(() => (root = mkdtempSync(join(tmpdir(), "notices-"))));
afterEach(() => rmSync(root, { recursive: true, force: true }));

test("takes every licence a package carries, wherever in it, and no source code", () => {
  const one = made("one", "MIT", {
    "LICENSE-MIT": MIT("One"),
    "third_party/fonts/LICENSE_FOXIT": "The fonts are somebody's.",
    NOTICE: "One was made by One.",
    "src/licence.rs": "fn licence() {}",
    "README.md": "One.",
  });
  expect(textsOf(one).map(({ file }) => file)).toEqual([
    "LICENSE-MIT",
    "NOTICE",
    "third_party/fonts/LICENSE_FOXIT",
  ]);
});

test("has each package by name, and each text once, with whoever it is of", () => {
  const text = notices([
    made("one", "MIT", { LICENSE: MIT("Ada") }),
    // The same text with other line ends and spaces.
    made("two", "MIT", { "license.txt": MIT("Ada").replaceAll("\n", "\r\n").replaceAll(" ", "  ") }),
    made("three", "MIT", { LICENSE: MIT("Grace") }),
  ]);
  expect(text).toMatch(/one 1\.0\.0 +MIT/);
  expect(text.match(/Copyright \(c\) +Ada/g)).toHaveLength(1);
  expect(text.match(/Copyright \(c\) Grace/g)).toHaveLength(1);
  expect(text).toMatch(/one 1\.0\.0, two 1\.0\.0/);
  expect(text).not.toContain("\r");
});

test("a package without a text is refused, unless its text was found elsewhere", () => {
  const bare = made("bare", "MIT", { "README.md": "Bare." });
  expect(() => notices([bare])).toThrow(/bare 1\.0\.0/);
  // objc2 is one of those: its text is in its repository, and here in scripts/notices/.
  expect(notices([made("objc2", "MIT", {})])).toContain("Mads Marquart");
  const now = made("objc2", "MIT", { LICENSE: MIT("Mads") });
  expect(() => notices([now])).toThrow(/objc2 .*of its own/);
});

test("says what LAME asks for, and has the texts that go with it", () => {
  const text = notices([]);
  expect(text.indexOf("LAME")).toBeLessThan(1200);
  expect(text).toContain("https://lame.sourceforge.io/");
  expect(text).toContain("Copyright (c) 1999-2000 Mark Taylor");
  for (const file of ["gpl-3.0", "lgpl-3.0", "lgpl-2.1"]) {
    const whole = readFileSync(`scripts/notices/${file}.txt`, "utf8");
    // As they are published, but for the marks at which a printer would begin a page.
    expect(text).toContain(whole.replaceAll("\f", "").trimEnd());
  }
});

test("names what is in the app and is no package", () => {
  const text = notices([]);
  for (const name of ["Kokoro-82M", "ONNX Runtime", "Misaki", "spaCy", "Peter Reid", "Visual C++"]) {
    expect(text).toContain(name);
  }
});
