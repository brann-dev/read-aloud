/** What this phone keeps for itself: which voices read to it, and how fast. */
import { SPEEDS } from "../backend/types";
import type { Speed } from "../backend/types";
import { stored } from "../settings/stored";

/** The voices that were chosen here, the last one first, with a space between them. */
const voices = stored("read-aloud.voice", (found) => found ?? "");
const REMEMBERED = 16;

/** None until one is chosen here: until then it is the computer's. */
export const chosenVoices = (): string[] => voices.read().split(" ").filter((id) => id !== "");

export function chooseVoice(id: string): void {
  const others = chosenVoices().filter((other) => other !== id);
  voices.write([id, ...others].slice(0, REMEMBERED).join(" "));
}

export const chosenSpeed = stored("read-aloud.speed", (found) => {
  const speed = SPEEDS.find((one) => String(one) === found);
  return speed === undefined ? "" : (String(speed) as `${Speed}`);
});

export function toSpeed(kept: string): Speed | null {
  return SPEEDS.find((one) => String(one) === kept) ?? null;
}
