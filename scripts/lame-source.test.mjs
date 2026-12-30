import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

import { lameSources } from "./lame-source.mjs";

test("names the two packages that have LAME in them, as Cargo.lock has them", () => {
  const sources = lameSources(readFileSync("Cargo.lock", "utf8"));
  expect(sources.map(({ name }) => name)).toEqual(["mp3lame-encoder", "mp3lame-sys"]);
  for (const { name, version, sha256, url, file } of sources) {
    expect(version).toMatch(/^\d+\.\d+\.\d+$/);
    expect(sha256).toMatch(/^[0-9a-f]{64}$/);
    expect(url).toBe(`https://static.crates.io/crates/${name}/${name}-${version}.crate`);
    expect(file).toBe(`lame-source_${name}-${version}.tar.gz`);
  }
});

test("a lockfile without them is no reason to go on", () => {
  expect(() => lameSources('[[package]]\nname = "anyhow"\nversion = "1.0.0"\n')).toThrow(/mp3lame/);
});
