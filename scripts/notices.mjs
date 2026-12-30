#!/usr/bin/env node
// Writes src-tauri/resources/licences.txt: the licences of everything the app is made of. Every
// installer carries that file, and the app shows it (Settings, Licences).
//
//   node scripts/notices.mjs            writes it; run it after changing a dependency
//   node scripts/notices.mjs --check    fails when it is out of date; CI runs this
//
// Rust packages: what `cargo tree` finds under the app for the systems it is given out for.
// That leaves out what only builds or tests it, and has some that are on one system only.
// Packages for the screens: those in package-lock.json that are not for development.
//
// Each package's texts are taken from the package itself. One that carries none is refused, until
// its text has been looked up and put into scripts/notices/ (WITHOUT_A_TEXT). What is in the app
// and is no package is in PARTS, by hand: change it when docs/dependencies.md changes there.
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, extname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const FILE = join(ROOT, "src-tauri", "resources", "licences.txt");
const SOURCE = "https://github.com/brann-dev/read-aloud";

/**
 * Our packages that end up in the installers. The MP3 files are written by `readaloud-export`, and
 * `readaloud-helper` is the program beside the app that speaks on a graphics card.
 */
const OURS = ["readaloud-app", "readaloud-export", "readaloud-helper"];
const FEATURES = "readaloud-helper/engine";
const TARGETS = [
  "x86_64-pc-windows-msvc",
  "aarch64-pc-windows-msvc",
  "aarch64-apple-darwin",
  "x86_64-unknown-linux-gnu",
  "aarch64-unknown-linux-gnu",
];

/** Packages that were published without their licence, and the text from their repository. */
const WITHOUT_A_TEXT = [
  // https://github.com/madsmtm/objc2, LICENSE-MIT.txt
  [/^(block2|dispatch2|objc2(-.+)?)$/, "objc2"],
  // https://github.com/RustAudio/dasp, LICENSE-MIT
  [/^dasp_(frame|sample)$/, "dasp"],
  // https://github.com/OpenByteDev/dlopen2, LICENSE
  [/^dlopen2(_derive)?$/, "dlopen2"],
  // https://github.com/wravery/webview2-rs, LICENSE
  [/^webview2-com(-sys|-macros)?$/, "webview2-com"],
  // https://github.com/LaurentMazare/xn, LICENSE-MIT, which names nobody
  [/^xn$/, "xn"],
];
/** The same, where another package from the same people has the very text. */
const AS_IN = new Map([
  ["alloc-stdlib", "alloc-no-stdlib"],
  ["pulp-wasm-simd-flag", "pulp"],
  // The Mozilla Public License 2.0 names nobody.
  ["selectors", "cssparser"],
]);

/** Licences of what lies in a package and is not compiled into the app. */
const NOT_IN_THE_APP = [
  // A copy of libdbus, for programs that do not use the system's.
  /^libdbus-sys\/vendor\//,
];

/** Short enough for a phone. */
const RULE = "=".repeat(40);
const WIDTH = 84;

const kept = (name) => clean(readFileSync(join(ROOT, "scripts", "notices", `${name}.txt`), "utf8"));
const APACHE = clean(readFileSync(join(ROOT, "LICENSE"), "utf8"));

const LAME = `Read Aloud uses LAME, <https://lame.sourceforge.io/>, to write MP3 files. LAME and its use are
covered by the GNU Lesser General Public License, version 3. That licence and the GNU General
Public License, version 3, which it adds to, are printed in full below.

  Copyright (c) 1999-2000 Mark Taylor
  Copyright (c) 2000-2005 Takehiro Tominaga
  Copyright (c) 2000-2019 Robert Hegemann
  Copyright (c) 2000-2005 Gabriel Bouvigne
  Copyright (c) 2000-2004 Alexander Leidinger
  and the others that its source files name.

LAME is compiled into the program, unchanged, from the packages mp3lame-sys and mp3lame-encoder,
which are under the same licence. You may change it, build Read Aloud with your LAME in it, and
take the program apart to find the mistakes in such a change. Everything that takes is free to
fetch: the complete source of each version of Read Aloud at ${SOURCE},
and the source of the two packages, with LAME in them, beside the installers on the same page.
How to build it is in docs/dependencies.md there, under "LAME and the LGPL".`;

/** What is in the app, or comes with it, and is no package. */
const PARTS = [
  {
    name: "The voices: Kokoro-82M v1.0",
    licence: "Apache-2.0",
    says: `By hexgrad, <https://huggingface.co/hexgrad/Kokoro-82M>, in the form that onnx-community made
of it, <https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX-timestamped>. The app fetches
them unchanged when it is first started, and the same in full detail when somebody asks for
it. Neither place has a notice of its own. The short
samples that come with the app were spoken by these voices. So were the sentences that the app has
learned from to find the words in a sound (crates/word-times).`,
    texts: [APACHE],
  },
  {
    name: "The voices of Storyteller: Phonon 31M English",
    licence: "Apache-2.0",
    says: `By Gradium, <https://huggingface.co/gradium/phonon-31m-en>, with twelve voices of
<https://huggingface.co/gradium/phonon-voices>. The app fetches them unchanged when somebody asks
for that set. The first place has the text of the licence and names nobody in it, the second says
the licence alone. The samples of that set were spoken by these voices.`,
    texts: [APACHE],
  },
  {
    name: "The voices of Audiobook: Ming 3.0 TTS 0.5B",
    licence: "MIT",
    says: `By inclusionAI, <https://huggingface.co/inclusionAI/Ming-3.0-tts-0.5B>, in the form that audio.cpp's
makers gave it, <https://huggingface.co/audio-cpp/Ming-3.0-TTS-0.5B-GGUF>. The app fetches it unchanged
when somebody asks for that set. The samples of the set were spoken by these voices.`,
    texts: [kept("ming")],
  },
  {
    name: "The voices of Characters: Qwen3-TTS 1.7B",
    licence: "Apache-2.0",
    says: `By Alibaba Cloud's Qwen team, <https://github.com/QwenLM/Qwen3-TTS>, in the form that audio.cpp's
makers gave it, <https://huggingface.co/audio-cpp/audio.cpp-gguf>. The app fetches it unchanged when
somebody asks for that set. Its voices are nobody's: each speaks like a short recording that comes with
the app, and that was made from a description by the same team's Qwen3-TTS VoiceDesign, which is under the
same licence. The samples of the set were spoken by these voices.`,
    texts: [APACHE],
  },
  {
    name: "What speaks on a graphics card: audio.cpp",
    licence: "Apache-2.0, MIT, BSD-3-Clause and Unicode",
    says: `By ShugoAI, <https://github.com/0xShug0/audio.cpp>, as files of its own beside the program, built
from its source with a file of ours in it. What it is made of itself is named below.`,
    texts: [APACHE, kept("audiocpp")],
  },
  {
    name: "How words are said: Misaki's dictionaries",
    licence: "Apache-2.0",
    says: `By hexgrad, <https://github.com/hexgrad/misaki>. They are in the package misaki-rs.`,
    texts: [APACHE],
  },
  {
    name: "Which word is a noun: from spaCy and its model en_core_web_sm",
    licence: "MIT",
    says: `By ExplosionAI, <https://github.com/explosion/spaCy>. The rules by which a sentence is cut into
words, and the weights of its word tagger. They are in the package misaki-rs.`,
    texts: [kept("spacy")],
  },
  {
    name: "How unknown words may be said: graphemes_to_phonemes_en_us and _en_gb",
    licence: "Apache-2.0",
    says: `By Peter Reid, <https://huggingface.co/PeterReid>, unchanged. Neither place has a notice of its own.`,
    texts: [APACHE],
  },
  {
    name: "ONNX Runtime",
    licence: "MIT",
    says: `By Microsoft, <https://github.com/microsoft/onnxruntime>, unchanged, as a file of its own beside
the program. Its licence and the long list of what it is made of itself are in the same folder,
as LICENSE.txt and ThirdPartyNotices.txt. The app shows them at the end of this page.`,
    texts: [],
  },
  {
    name: "Rust's standard library",
    licence: "MIT OR Apache-2.0",
    says: `By the Rust Project, <https://github.com/rust-lang/rust>.`,
    texts: [kept("rust")],
  },
  {
    name: "SQLite",
    licence: "in the public domain",
    says: `<https://sqlite.org/copyright.html>. It is in the package libsqlite3-sys.`,
    texts: [],
  },
  {
    name: "On Windows only: the loader of Microsoft's WebView2",
    licence: "BSD-3-Clause",
    says: `It is in the package webview2-com-sys. WebView2 itself is a part of Windows.`,
    texts: [kept("webview2-sdk")],
  },
  {
    name: "On Windows only: Microsoft's Visual C++ Runtime",
    licence: "Microsoft's own, not open source",
    says: `Four files beside the program, unchanged, which ONNX Runtime needs: msvcp140.dll, msvcp140_1.dll,
vcruntime140.dll and vcruntime140_1.dll. Copyright (c) Microsoft Corporation. All rights
reserved. Microsoft allows programs built with Visual Studio to bring them along
(<https://aka.ms/vs/17/redistribution>) on terms that hold for you too. They are licensed to you,
not sold, as a part of Read Aloud. You may pass them on only unchanged, as a part of Read Aloud,
and on these terms. You may not reverse engineer, decompile or disassemble them, or work around
their technical limits, except where the law allows it all the same or where a licence of
something open source in them does. They come as they are, without a warranty of any kind.`,
    texts: [],
  },
  {
    name: "In the AppImage only: the system's web view and what is under it",
    licence: "LGPL-2.1-or-later and others",
    says: `WebKitGTK, GTK, GLib, GStreamer and the libraries they need, from Ubuntu 22.04, unchanged. Each is a
file of its own. The notices of each are in the image, in usr/share/doc/PACKAGE/copyright: to see
them, or to put other libraries in their place, unpack it with --appimage-extract. Their source is
at <https://launchpad.net/ubuntu/jammy>, by the name of the package. Where those notices send you to
/usr/share/common-licenses, the texts are printed here: the GNU Lesser General Public License,
version 2.1, below, and version 3 of it and of the GNU General Public License further up. You may
choose version 3 wherever a notice says "or any later version".`,
    texts: [kept("lgpl-2.1")],
  },
  {
    name: "In the AppImage only: the small program at its beginning",
    licence: "MIT, LGPL-2.1, BSD-2-Clause, BSD-3-Clause and Zlib",
    says: `The runtime of AppImage, <https://github.com/AppImage/type2-runtime>, which has its source and says
how to build it, with musl, libfuse, squashfuse, libzstd and zlib in it. Started with
--appimage-help, the image says under which licence each of them is.`,
    texts: [],
  },
];

function clean(text) {
  return text.replaceAll("\r", "").replaceAll("\f", "").replace(/[ \t]+$/gm, "").replace(/^\n+|\s+$/g, "");
}

/** Two texts are the same when only their spaces, their marks and the form of a link differ. */
function letters(text) {
  return text.toLowerCase().replaceAll("https://", "http://").replace(/[^\p{L}\p{N}]/gu, "");
}

/**
 * The licences that a package carries, by the names people give to such files.
 * @param {{ name: string, folder: string }} entry
 */
export function textsOf({ name, folder }) {
  const found = [];
  const look = (inside) => {
    for (const entry of readdirSync(inside, { withFileTypes: true })) {
      const path = join(inside, entry.name);
      if (entry.isDirectory()) {
        if (entry.name !== "node_modules") look(path);
        continue;
      }
      if (!/^(licen[cs]e|copying|copyright|notice|unlicen[cs]e)/i.test(entry.name)) continue;
      if (/^\.(rs|c|cc|h|py|go|js|ts|pl|json|toml|html)$/.test(extname(entry.name))) continue;
      const file = relative(folder, path).replaceAll("\\", "/");
      if (NOT_IN_THE_APP.some((pattern) => pattern.test(`${name}/${file}`))) continue;
      const text = clean(readFileSync(path, "utf8"));
      if (text !== "") found.push({ file, text });
    }
  };
  look(folder);
  return found.sort((a, b) => (a.file < b.file ? -1 : 1));
}

/**
 * The whole file, for these packages and for PARTS.
 * @param {{ name: string, version: string, licence: string, folder: string }[]} packages
 */
export function notices(packages) {
  const title = ({ name, version }) => `${name} ${version}`;
  const groups = new Map();
  const missing = [];
  const add = (entry, text) => {
    const key = letters(text);
    const group = groups.get(key) ?? { text, of: [] };
    if (!group.of.includes(title(entry))) group.of.push(title(entry));
    groups.set(key, group);
  };
  const ordered = [...packages].sort((a, b) => (title(a) < title(b) ? -1 : 1));
  for (const entry of ordered) {
    const texts = textsOf(entry).map(({ text }) => text);
    const lookedUp = WITHOUT_A_TEXT.find(([pattern]) => pattern.test(entry.name));
    const other = AS_IN.get(entry.name);
    if (texts.length > 0) {
      if (lookedUp ?? other) throw new Error(`${title(entry)} has a licence of its own by now: take it out of scripts/notices.mjs`);
    } else if (lookedUp) {
      texts.push(kept(lookedUp[1]));
    } else if (other !== undefined) {
      const from = packages.find(({ name }) => name === other);
      if (from) texts.push(...textsOf(from).map(({ text }) => text));
    }
    if (texts.length === 0) missing.push(title(entry));
    texts.forEach((text) => add(entry, text));
  }
  if (missing.length > 0) {
    throw new Error(`No licence text in ${missing.join(", ")}: look it up in its repository, and see WITHOUT_A_TEXT in scripts/notices.mjs`);
  }

  const width = Math.max(0, ...ordered.map((entry) => title(entry).length));
  const heading = (text) => `${RULE}\n${text}\n${RULE}`;
  const byUse = [...groups.values()].sort((a, b) => b.of.length - a.of.length || (a.of[0] < b.of[0] ? -1 : 1));
  const sections = [
    heading("Read Aloud, and what it is made of"),
    flow(`Read Aloud is free software under the Apache License, version 2.0. Its source is at
<${SOURCE}>.`),
    flow(LAME),
    flow(`This page has, one after another: the licence of Read Aloud; those of LAME; what else is in the
app and is no package; the packages it is built from, by name; and their licences, each once.
Some of them are only in the app for one system. This is made by scripts/notices.mjs.`),
    heading("Read Aloud: Apache License, version 2.0"),
    APACHE,
    heading("LAME: GNU Lesser General Public License, version 3"),
    kept("lgpl-3.0"),
    heading("LAME: GNU General Public License, version 3"),
    kept("gpl-3.0"),
  ];
  for (const { name, licence, says, texts } of PARTS) {
    sections.push(heading(name), `Licence: ${licence}\n${flow(says)}`);
    for (const text of texts) sections.push(text === APACHE ? "The Apache License, version 2.0, is printed above." : text);
  }
  sections.push(
    heading("The packages"),
    flow(`Each is used unchanged. The source of a Rust package is at https://crates.io/crates/NAME, that of
one whose name begins with @, or that is about React, at https://www.npmjs.com/package/NAME.`),
    ordered.map((entry) => `${title(entry).padEnd(width)}  ${entry.licence}`).join("\n"),
  );
  for (const { text, of } of byUse) sections.push(heading(wrap(of.join(", "), WIDTH)), text);
  return `${sections.join("\n\n")}\n`;
}

/** Our own words, in lines that fit the page. What is indented stays as it is. */
function flow(text) {
  const parts = text.split("\n\n");
  return parts.map((part) => (/^ /m.test(part) ? part : wrap(part, WIDTH, /\s+/))).join("\n\n");
}

function wrap(text, width, between = /(?<=,) /) {
  const lines = [""];
  for (const word of text.split(between)) {
    const line = lines.at(-1);
    if (line === "") lines[lines.length - 1] = word;
    else if (line.length + 1 + word.length <= width) lines[lines.length - 1] = `${line} ${word}`;
    else lines.push(word);
  }
  return lines.join("\n");
}

function rustPackages() {
  const cargo = (...words) =>
    execFileSync("cargo", words, { cwd: ROOT, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
  const tree = cargo(
    ...["tree", "--locked", "--edges", "normal", "--prefix", "none", "--no-dedupe", "--format", "{p}"],
    ...OURS.flatMap((name) => ["--package", name]),
    ...["--features", FEATURES],
    ...TARGETS.flatMap((target) => ["--target", target]),
  );
  const wanted = new Set(tree.split("\n").map((line) => line.split(" ").slice(0, 2).join(" ")));
  const metadata = JSON.parse(cargo("metadata", "--format-version", "1", "--locked"));
  const ours = new Set(metadata.workspace_members);
  return metadata.packages
    .filter(({ id, name, version }) => !ours.has(id) && wanted.has(`${name} v${version}`))
    .map(({ name, version, license, manifest_path }) => ({
      ...{ name, version, licence: license ?? "see its text" },
      folder: dirname(manifest_path),
    }));
}

function screenPackages() {
  const lock = JSON.parse(readFileSync(join(ROOT, "package-lock.json"), "utf8"));
  return Object.entries(lock.packages)
    .filter(([path, { dev }]) => path !== "" && dev !== true)
    .map(([path, { version, license }]) => ({
      ...{ name: path.replace(/^.*node_modules\//, ""), version, licence: license ?? "see its text" },
      folder: join(ROOT, path),
    }));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const packages = [...rustPackages(), ...screenPackages()];
    const text = notices(packages);
    const check = process.argv.includes("--check");
    if (!check) writeFileSync(FILE, text);
    else if (clean(readFileSync(FILE, "utf8")) !== clean(text)) {
      throw new Error("src-tauri/resources/licences.txt is out of date: run node scripts/notices.mjs, and commit it.");
    }
    console.log(`${packages.length} packages, ${Math.round(text.length / 1000)} KB, ${check ? "up to date" : "written"}`);
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  }
}
