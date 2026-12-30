// The voices' samples that come with the app: each voice says a short line with its own
// name in it, spoken by the app's engine through the command-line tool. Files only: nothing
// is played. Needs the voices (`cargo run --release -p readaloud-cli -- fetch storyteller`, and
// `fetch better`). Those of `ming` and `qwen` also need a graphics card, and what speaks on it:
// `node scripts/build-voices.mjs` and `cargo build --release -p readaloud-helper --features engine`.
//   node scripts/make-samples.mjs [LEVEL...]     all sets of voices, or only these
//
// The files are kept in the repository: ID.wav for the standard set, and LEVEL-ID.wav for each
// other one, so that it can be heard before it is fetched. Make them again when a voice
// or a level is added, or when anything changes in how the engine speaks.
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";

const FOLDER = "src-tauri/resources/samples";
// As loud as a page that is read (docs/results/speech-engines.md). With the voices' own gains,
// which were found on such a page, lines as short as these are up to 2.9 dB apart, and the
// samples are heard one right after another.
const LOUDNESS = "-21";
const line = (name) => `Hello, I'm ${name}. This is how I sound when I read to you.`;

// As in crates/voices/src/levels.rs.
const LEVELS = ["standard", "storyteller", "ming", "qwen", "better"];
const asked = process.argv.slice(2);
const levels = asked.length === 0 ? LEVELS : asked;

const readaloud = (...args) =>
  execFileSync("cargo", ["run", "--quiet", "--release", "-p", "readaloud-cli", "--", ...args], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });

// A voice a line: its id, its name, and what kind of voice it is.
const voicesOf = (level) =>
  readaloud("voices", "--level", level)
    .trim()
    .split("\n")
    .map((voice) => voice.split(/\s+/, 2));

mkdirSync(FOLDER, { recursive: true });
for (const level of levels) {
  for (const [id, name] of voicesOf(level)) {
    const file = `${FOLDER}/${level === "standard" ? id : `${level}-${id}`}.wav`;
    const how = ["--level", level, "--voice", id, "--loudness", LOUDNESS];
    readaloud("speak", ...how, "--out", file, line(name));
    // Speech, and about four seconds of it.
    execFileSync("node", ["scripts/check-wav.mjs", file, "3", "6"], { stdio: "inherit" });
  }
}
