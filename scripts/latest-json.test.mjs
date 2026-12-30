import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, expect, test } from "vitest";

import { describeRelease } from "./latest-json.mjs";

/** A key pair and signatures as `tauri signer` writes them: minisign's files, in base64. */
function makeKey() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const id = randomBytes(8);
  const raw = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url");
  const lines = (...all) => Buffer.from(`${all.join("\n")}\n`).toString("base64");
  const packed = (kind, bytes) => Buffer.concat([Buffer.from(kind), id, bytes]).toString("base64");
  return {
    pubkey: lines("untrusted comment: minisign public key", packed("Ed", raw)),
    sign: (bytes, version) => {
      const signature = sign(null, createHash("blake2b512").update(bytes).digest(), privateKey);
      const comment = version === null ? "timestamp:1\tfile:x" : `timestamp:1\tfile:x\tversion:${version}`;
      const both = sign(null, Buffer.concat([signature, Buffer.from(comment)]), privateKey);
      return lines(
        "untrusted comment: signature from tauri secret key",
        packed("ED", signature),
        `trusted comment: ${comment}`,
        both.toString("base64"),
      );
    },
  };
}

const NAMES = [
  "Read-Aloud_0.2.0_amd64.AppImage",
  "Read-Aloud_0.2.0_x64-setup.exe",
  "Read-Aloud_0.2.0_aarch64.app.tar.gz",
];
const key = makeKey();
const release = { repository: "somebody/read-aloud", tag: "v0.2.0", pubkey: key.pubkey };
let folder;

/** What the three builds leave: the installers, and beside three of them a signature. */
function build(name, version = "0.2.0", { by = key, bytes = Buffer.from(`made up: ${name}`) } = {}) {
  writeFileSync(join(folder, name), bytes);
  writeFileSync(join(folder, `${name}.sig`), by.sign(bytes, version));
}

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), "latest-json-"));
  for (const name of ["Read-Aloud_0.2.0_amd64.deb", "Read-Aloud_0.2.0_aarch64.dmg"]) {
    writeFileSync(join(folder, name), "made up");
  }
});
afterEach(() => rmSync(folder, { recursive: true, force: true }));

test("names a file and its signature for each system, where the release will have them", () => {
  NAMES.forEach((name) => build(name));
  const { version, pub_date, platforms } = describeRelease({ ...release, folder });
  expect(version).toBe("0.2.0");
  expect(new Date(pub_date).toISOString()).toBe(pub_date);
  expect(Object.keys(platforms).sort()).toEqual(["darwin-aarch64", "linux-x86_64", "windows-x86_64"]);
  expect(platforms["linux-x86_64"]).toEqual({
    url: "https://github.com/somebody/read-aloud/releases/download/v0.2.0/Read-Aloud_0.2.0_amd64.AppImage",
    signature: readFileSync(join(folder, `${NAMES[0]}.sig`), "utf8"),
  });
  expect(platforms["windows-x86_64"].url).toMatch(/_x64-setup\.exe$/);
  expect(platforms["darwin-aarch64"].url).toMatch(/_aarch64\.app\.tar\.gz$/);
});

test("without any signature there is nothing to describe", () => {
  NAMES.forEach((name) => writeFileSync(join(folder, name), "made up"));
  expect(describeRelease({ ...release, folder })).toBeNull();
});

test("a system that is missing would never hear of a version again: refused", () => {
  NAMES.slice(1).forEach((name) => build(name));
  expect(() => describeRelease({ ...release, folder })).toThrow(/linux-x86_64/);
  // The file is there, and its signature is not.
  writeFileSync(join(folder, NAMES[0]), "made up");
  expect(() => describeRelease({ ...release, folder })).toThrow(/linux-x86_64/);
});

test("two files for one system are refused", () => {
  NAMES.forEach((name) => build(name));
  build("Read-Aloud_0.1.0_amd64.AppImage", "0.1.0");
  expect(() => describeRelease({ ...release, folder })).toThrow(/two|2/);
});

test("what the app would refuse is refused here", () => {
  NAMES.forEach((name) => build(name));
  const again = () => describeRelease({ ...release, folder });
  build(NAMES[1], "0.1.0");
  expect(again).toThrow(/signed for version 0\.1\.0/);
  build(NAMES[1], null);
  expect(again).toThrow(/signed for no version/);
  build(NAMES[1], "0.2.0", { by: makeKey() });
  expect(again).toThrow(/another key/);
  build(NAMES[1]);
  writeFileSync(join(folder, NAMES[1]), "something else");
  expect(again).toThrow(/does not fit/);
  // The version that it was signed for is itself signed.
  build(NAMES[1], "0.1.0");
  const changed = Buffer.from(readFileSync(join(folder, `${NAMES[1]}.sig`), "utf8"), "base64").toString();
  const sig = Buffer.from(changed.replace("version:0.1.0", "version:0.2.0")).toString("base64");
  writeFileSync(join(folder, `${NAMES[1]}.sig`), sig);
  expect(again).toThrow(/comment/);
});

test("a tag that is no version is refused", () => {
  NAMES.forEach((name) => build(name));
  expect(() => describeRelease({ ...release, folder, tag: "vnext" })).toThrow(/vnext/);
});
