/** The sleep timer of the made-up backend: it looks once a second whether something is read. */
import { observable } from "./observable";
import type { SleepChoice, SleepTimer } from "./types";

const LOOK_EVERY_MS = 1000;

export function createSleepTimer(isPlaying: () => boolean) {
  const timer = observable<SleepTimer>({ choice: "off", minutesLeft: null });
  let leftMs = 0;
  let looking: ReturnType<typeof setInterval> | undefined;

  function set(choice: SleepChoice): void {
    clearInterval(looking);
    if (typeof choice === "number") {
      leftMs = choice * 60_000;
      looking = setInterval(look, LOOK_EVERY_MS);
      timer.set({ choice, minutesLeft: choice });
    } else {
      timer.set({ choice, minutesLeft: null });
    }
  }

  function look(): void {
    if (!isPlaying()) return;
    leftMs = Math.max(0, leftMs - LOOK_EVERY_MS);
    const { choice, minutesLeft } = timer.get();
    const now = Math.max(1, Math.ceil(leftMs / 60_000));
    if (now !== minutesLeft) timer.set({ choice, minutesLeft: now });
  }

  return {
    state: timer.get,
    onChange: timer.onChange,
    set,
    /** Whether the reading is to pause at the end of a sentence, which may end a chapter too. */
    isDue: (chapterEnds: boolean): boolean => {
      const { choice } = timer.get();
      return typeof choice === "number" ? leftMs === 0 : choice === "end-of-chapter" && chapterEnds;
    },
  };
}
