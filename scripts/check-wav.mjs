// Is this WAV file speech? Used after a build to see that the engine really spoke:
// the file must be 16-bit mono, between MIN and MAX seconds long, and not silent.
//   node scripts/check-wav.mjs FILE [MIN_SECONDS] [MAX_SECONDS]
import { readFileSync } from "node:fs";

const [file, least = "1", most = "60"] = process.argv.slice(2);
if (!file) {
  console.error("usage: node scripts/check-wav.mjs FILE [MIN_SECONDS] [MAX_SECONDS]");
  process.exit(2);
}
const bytes = readFileSync(file);
const fail = (why) => {
  console.error(`${file}: ${why}`);
  process.exit(1);
};
if (bytes.length < 44 || bytes.toString("latin1", 0, 4) !== "RIFF" || bytes.toString("latin1", 8, 12) !== "WAVE") {
  fail("not a WAV file");
}
const channels = bytes.readUInt16LE(22);
const rate = bytes.readUInt32LE(24);
const bits = bytes.readUInt16LE(34);
if (channels !== 1 || bits !== 16) fail(`expected 16-bit mono, found ${bits}-bit with ${channels} channels`);

const samples = Math.floor((bytes.length - 44) / 2);
const seconds = samples / rate;
let peak = 0;
let loud = 0;
for (let at = 0; at < samples; at += 1) {
  const level = Math.abs(bytes.readInt16LE(44 + at * 2));
  if (level > peak) peak = level;
  if (level > 1000) loud += 1;
}
const share = loud / Math.max(samples, 1);
console.log(`${file}: ${seconds.toFixed(1)} s at ${rate} Hz, peak ${(peak / 32768).toFixed(2)}, ${(share * 100).toFixed(0)}% above -30 dB`);
if (seconds < Number(least) || seconds > Number(most)) fail(`expected ${least} to ${most} seconds`);
if (peak < 3000) fail("it is silent");
if (share < 0.2) fail("it is mostly silence");
