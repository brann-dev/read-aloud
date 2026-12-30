#!/usr/bin/env node
// Puts the source of LAME, as it is compiled into the app, into a folder: for the release, beside
// the installers. The LGPL asks for it (docs/dependencies.md, "LAME and the LGPL").
//
//   node scripts/lame-source.mjs FOLDER
//
// It is in two packages of crates.io, unchanged, and is fetched from there in the versions that
// Cargo.lock names and held against its checksums.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const PACKAGES = ["mp3lame-encoder", "mp3lame-sys"];

/** @param {string} lock what is in Cargo.lock */
export function lameSources(lock) {
  return PACKAGES.map((name) => {
    const entry = lock.split("[[package]]").find((one) => one.includes(`\nname = "${name}"\n`));
    const version = /^version = "(.+)"$/m.exec(entry ?? "")?.[1];
    const sha256 = /^checksum = "(.+)"$/m.exec(entry ?? "")?.[1];
    if (version === undefined || sha256 === undefined) throw new Error(`${name} is not in Cargo.lock`);
    return {
      ...{ name, version, sha256 },
      url: `https://static.crates.io/crates/${name}/${name}-${version}.crate`,
      // What crates.io calls a .crate is a .tar.gz, and a person can open that.
      file: `lame-source_${name}-${version}.tar.gz`,
    };
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const folder = process.argv[2];
  if (folder === undefined) {
    console.error("Usage: node scripts/lame-source.mjs FOLDER");
    process.exit(2);
  }
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  for (const { url, sha256, file } of lameSources(readFileSync(join(root, "Cargo.lock"), "utf8"))) {
    const answer = await fetch(url);
    if (!answer.ok) throw new Error(`${url}: ${answer.status} ${answer.statusText}`);
    const bytes = Buffer.from(await answer.arrayBuffer());
    const found = createHash("sha256").update(bytes).digest("hex");
    if (found !== sha256) throw new Error(`${url} has the SHA-256 ${found}, and Cargo.lock says ${sha256}`);
    writeFileSync(join(folder, file), bytes);
    console.log(`${file}: ${bytes.length} bytes`);
  }
}
