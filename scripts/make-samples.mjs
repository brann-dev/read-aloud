// The voices' samples that come with the app: each voice says a short line with its own
// name in it, spoken by the app's engine through the command-line tool. Files only: nothing
// is played. Needs the voices (`cargo run --release -p readaloud-cli -- fetch`).
//   node scripts/make-samples.mjs
//
// The files are kept in the repository. Make them again when a voice is added, or when
// anything changes in how the engine speaks.
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";

const FOLDER = "src-tauri/resources/samples";
const line = (name) => `Hello, I'm ${name}. This is how I sound when I read to you.`;
// The names that no dictionary has, and that the guess from their spelling gets wrong: the
// sounds are given with them.
const SAID = { Nicole: "[Nicole](/nɪkˈOl/)", Fenrir: "[Fenrir](/fˈɛnɹɪɹ/)" };

const readaloud = (...args) =>
  execFileSync("cargo", ["run", "--quiet", "--release", "-p", "readaloud-cli", "--", ...args], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });

// A voice a line: its id, its name, and what kind of voice it is.
const voices = readaloud("voices")
  .trim()
  .split("\n")
  .map((voice) => voice.split(/\s+/, 2));

mkdirSync(FOLDER, { recursive: true });
for (const [id, name] of voices) {
  const file = `${FOLDER}/${id}.wav`;
  readaloud("speak", "--voice", id, "--out", file, line(SAID[name] ?? name));
  // Speech, and about four seconds of it.
  execFileSync("node", ["scripts/check-wav.mjs", file, "3", "6"], { stdio: "inherit" });
}
