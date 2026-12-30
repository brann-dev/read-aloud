/** What this phone keeps for itself: which voice reads to it, and how fast. */
import { SPEEDS } from "../backend/types";
import type { Speed } from "../backend/types";
import { stored } from "../settings/stored";

/** Empty until one is chosen here: until then it is the computer's. */
export const chosenVoice = stored("read-aloud.voice", (found) => found ?? "");

export const chosenSpeed = stored("read-aloud.speed", (found) => {
  const speed = SPEEDS.find((one) => String(one) === found);
  return speed === undefined ? "" : (String(speed) as `${Speed}`);
});

export function toSpeed(kept: string): Speed | null {
  return SPEEDS.find((one) => String(one) === kept) ?? null;
}
