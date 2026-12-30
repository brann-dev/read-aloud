/** The levels of voice quality, made up: nothing is downloaded, and nothing sounds otherwise. */
import { observable } from "./observable";
import { LEVELS } from "./types";
import type { Keeps, Level, LevelId, Problem, Quality, QualityChooser } from "./types";

/**
 * As `?fake=` names them: the better one is in use; it is here and not in use; it is on its way, was
 * stopped, and does not keep up. A slow computer keeps up with the first one only just. And why it
 * cannot be had, or not be removed.
 */
export const QUALITY_STATES = [
  "better-here",
  "better-coming",
  "better-stopped",
  "better-behind",
  "better-offline",
  "better-no-space",
  "better-damaged",
  "better-needed",
  "better",
] as const;

export type QualityOptions = {
  quality: (typeof QUALITY_STATES)[number] | null;
  slowComputer: boolean;
};

const BYTES: Record<LevelId, number> = { standard: 98_627_935, better: 325_532_171 };
const TICK_MS = 100;
const TICKS = 80;
const READY_MS = 1200;
const FIND_MS = 1500;

export function createQuality(
  { quality: asked, slowComputer }: QualityOptions,
  player: { sample: (id: string) => void; speakAnew: () => void },
): QualityChooser {
  const quality = observable<Quality>(begun());
  let timer: ReturnType<typeof setInterval> | undefined;

  function begun(): Quality {
    const isUsed = asked === "better" || asked === "better-behind" || asked === "better-needed";
    const known = { bytes: BYTES.better, marksWords: true, keepsUp: null };
    const doneBytes = 120_000_000;
    const better: Level =
      isUsed || asked === "better-here"
        ? { id: "better", ...known, state: "here" }
        : asked === "better-coming"
          ? { id: "better", ...known, state: "fetching", doneBytes }
          : asked === "better-stopped"
            ? { id: "better", ...known, state: "stopped", doneBytes, problem: null }
            : { id: "better", ...known, state: "absent" };
    const standard: Level = {
      id: "standard",
      bytes: BYTES.standard,
      marksWords: true,
      keepsUp: null,
      state: "here",
    };
    return {
      levels: [standard, better],
      using: isUsed ? "better" : "standard",
      next: asked === "better-coming" ? "better" : null,
      goBackTo: asked === "better-behind" ? "standard" : null,
    };
  }

  const level = (id: LevelId): Level => {
    const found = quality.get().levels.find((one) => one.id === id);
    if (found === undefined) throw problem("other", `there is no level ${id}`);
    return found;
  };

  function put(id: LevelId, state: object, more: Partial<Quality> = {}): void {
    const levels = quality.get().levels.map((one) => {
      const { bytes, marksWords, keepsUp } = one;
      return one.id === id ? ({ id, bytes, marksWords, keepsUp, ...state } as Level) : one;
    });
    quality.set({ ...quality.get(), levels, ...more });
  }

  function use(id: LevelId): void {
    quality.set({ ...quality.get(), using: id, next: null, goBackTo: null });
    player.speakAnew();
    find();
  }

  /** Halfway the ones that fail do. */
  function fetchMore(id: LevelId, doneBytes: number): void {
    const { bytes } = level(id);
    const fails = failureOf(asked);
    if (fails !== null && (fails === "offline" || doneBytes > bytes / 2)) {
      clearInterval(timer);
      const left = fails === "damaged" ? 0 : fails === "offline" ? 0 : doneBytes;
      return put(id, { state: "stopped", doneBytes: left, problem: problem(fails, "made up") }, { next: null });
    }
    if (doneBytes < bytes) return put(id, { state: "fetching", doneBytes });
    clearInterval(timer);
    put(id, { state: "here" });
    if (quality.get().next === id) setTimeout(() => quality.get().next === id && use(id), READY_MS);
  }

  function find(): void {
    const { using } = quality.get();
    const keeps = (id: LevelId): Keeps =>
      !slowComputer ? "well" : id === "standard" ? "just" : "not";
    const levels = quality.get().levels.map((one) => {
      const measured = one.id === using || one.keepsUp?.measured === true;
      return { ...one, keepsUp: { normal: keeps(one.id), double: keeps(one.id), measured } };
    });
    quality.set({ ...quality.get(), levels });
  }

  return {
    state: async () => quality.get(),
    onChange: quality.onChange,
    choose: async (id) => {
      const now = quality.get();
      if (now.using === id) return quality.set({ ...now, next: null });
      const wanted = level(id);
      if (wanted.state === "here") {
        quality.set({ ...now, next: id });
        setTimeout(() => quality.get().next === id && use(id), READY_MS);
        return;
      }
      let doneBytes = wanted.state === "absent" ? 0 : wanted.doneBytes;
      put(id, { state: "fetching", doneBytes }, { next: id });
      clearInterval(timer);
      timer = setInterval(() => fetchMore(id, (doneBytes += wanted.bytes / TICKS)), TICK_MS);
    },
    stop: async (id) => {
      clearInterval(timer);
      const now = level(id);
      if (now.state !== "fetching") return;
      put(id, { state: "stopped", doneBytes: now.doneBytes, problem: null }, { next: null });
    },
    remove: async (id) => {
      if (id === LEVELS[0]) throw problem("other", "it is always there");
      if (asked === "better-needed") throw problem("still-needed", "made up");
      const wasUsed = quality.get().using === id;
      put(id, { state: "absent" });
      if (wasUsed) use(LEVELS[0]);
    },
    sample: async (id) => player.sample(id),
    find: async () => void setTimeout(find, FIND_MS),
    stay: async () => quality.set({ ...quality.get(), goBackTo: null }),
  };
}

function failureOf(asked: QualityOptions["quality"]): Problem["kind"] | null {
  switch (asked) {
    case "better-offline":
      return "offline";
    case "better-no-space":
      return "no-space";
    case "better-damaged":
      return "damaged";
    default:
      return null;
  }
}

function problem(kind: Problem["kind"], detail: string): Problem {
  return { kind, detail };
}
