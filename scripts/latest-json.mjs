#!/usr/bin/env node
// Writes FOLDER/latest.json, which the app reads to find out whether there is a newer version
// (src-tauri/src/updates.rs). It is attached to the release beside the installers it names.
//
//   node scripts/latest-json.mjs FOLDER OWNER/REPOSITORY TAG
//
// FOLDER has the installers of all three systems with their signatures (`NAME.sig`), as the
// Build workflow leaves them. Every signature is held against the key in tauri.conf.json, and
// the version it was made for against the tag, as the app will do. A release that lacks a
// system is refused: that system's apps would look and find nothing. One without any
// signature, from a build that had no key, gets no latest.json, and ends with 0.
import { createHash, createPublicKey, verify } from "node:crypto";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** Which file each system's app replaces itself with. The `.deb` and the `.dmg` are for people. */
const SYSTEMS = {
  "linux-x86_64": /_amd64\.AppImage$/,
  "windows-x86_64": /_x64-setup\.exe$/,
  "darwin-aarch64": /_aarch64\.app\.tar\.gz$/,
};

/**
 * What latest.json says, or null when nothing in the folder is signed.
 * @param {{ folder: string, repository: string, tag: string, pubkey: string }} release
 */
export function describeRelease({ folder, repository, tag, pubkey }) {
  const version = /^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/.exec(tag)?.[1];
  if (version === undefined) throw new Error(`The tag ${tag} names no version, as v1.2.3 does.`);
  const files = readdirSync(folder);
  if (!files.some((name) => name.endsWith(".sig"))) return null;

  const platforms = Object.entries(SYSTEMS).map(([system, pattern]) => {
    const [name, ...more] = files.filter((file) => pattern.test(file));
    if (name === undefined) throw new Error(`There is no file for ${system}.`);
    if (more.length > 0) throw new Error(`There are ${more.length + 1} files for ${system}.`);
    if (!existsSync(join(folder, `${name}.sig`))) throw new Error(`${name}, for ${system}, is not signed.`);
    const signature = readFileSync(join(folder, `${name}.sig`), "utf8").trim();
    const signedFor = check(readFileSync(join(folder, name)), signature, pubkey, name);
    if (signedFor !== version) {
      throw new Error(`${name} was signed for ${signedFor === null ? "no version" : `version ${signedFor}`}, and the tag is ${tag}.`);
    }
    const url = `https://github.com/${repository}/releases/download/${tag}/${encodeURIComponent(name)}`;
    return [system, { url, signature }];
  });
  return { version, pub_date: new Date().toISOString(), platforms: Object.fromEntries(platforms) };
}

/**
 * Holds a minisign signature against the key and the file, and returns the version it was made
 * for. The format: https://jedisct1.github.io/minisign/#signature-format
 */
function check(bytes, signature, pubkey, name) {
  const lines = (text) => Buffer.from(text, "base64").toString("utf8").split("\n");
  const unpack = (line) => {
    const all = Buffer.from(line ?? "", "base64");
    return { kind: all.toString("latin1", 0, 2), id: all.subarray(2, 10), rest: all.subarray(10) };
  };
  const key = unpack(lines(pubkey)[1]);
  const [, signed, comment, both] = lines(signature);
  const { kind, id, rest } = unpack(signed);
  if (kind !== "ED") throw new Error(`${name}: this is no signature of the kind that Tauri makes.`);
  if (!id.equals(key.id)) throw new Error(`${name} was signed with another key than the app's.`);
  const jwk = { kty: "OKP", crv: "Ed25519", x: key.rest.toString("base64url") };
  const publicKey = createPublicKey({ key: jwk, format: "jwk" });
  if (!verify(null, createHash("blake2b512").update(bytes).digest(), publicKey, rest)) {
    throw new Error(`${name} does not fit its signature.`);
  }
  const says = (comment ?? "").replace(/^trusted comment: /, "");
  if (!verify(null, Buffer.concat([rest, Buffer.from(says)]), publicKey, Buffer.from(both ?? "", "base64"))) {
    throw new Error(`${name}: the comment in its signature was changed.`);
  }
  const version = says.split("\t").find((field) => field.startsWith("version:"));
  return version === undefined ? null : version.slice("version:".length);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [folder, repository, tag] = process.argv.slice(2);
  if (tag === undefined) {
    console.error("Usage: node scripts/latest-json.mjs FOLDER OWNER/REPOSITORY TAG");
    process.exit(2);
  }
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const config = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
  try {
    const release = describeRelease({ folder, repository, tag, pubkey: config.plugins.updater.pubkey });
    if (release === null) {
      console.log("::warning::Nothing here is signed, so there is no latest.json: no app will find this version by itself.");
    } else {
      writeFileSync(join(folder, "latest.json"), `${JSON.stringify(release, null, 2)}\n`);
      console.log(`latest.json: ${release.version} for ${Object.keys(release.platforms).join(", ")}`);
    }
  } catch (error) {
    console.error(`::error::${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
