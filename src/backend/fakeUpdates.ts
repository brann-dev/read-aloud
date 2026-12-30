/** Newer versions of the app, made up. Nothing is fetched, and nothing is started again. */
import { version } from "../../package.json";
import { observable } from "./observable";
import type { NewVersion, Problem, Updater, Updates } from "./types";

/** As `?fake=` names them. Each longer name is looked for before the one it begins with. */
export const UPDATE_STATES = [
  "update-by-hand",
  "update-stuck",
  "update-comes",
  "update-offline",
  "update-interrupted",
  "update-damaged",
  "update-no-space",
  "update-other",
  "update",
] as const;

export type UpdateOptions = { update: (typeof UPDATE_STATES)[number] | null };

const NEWER = "0.2.0";
const LOOK_MS = 600;
const TICK_MS = 100;
const TOTAL_BYTES = 110_000_000;
const BYTES_PER_TICK = 5_500_000;

export function createUpdater({ update }: UpdateOptions): Updater {
  const updates = observable<Updates>({ version, newer: first(update) });
  const say = (newer: NewVersion): void => updates.set({ version, newer });

  function answer(): void {
    if (update === "update-comes") return fetchMore(0);
    const kind = failureOf(update);
    say(kind === null ? { state: "newest" } : { state: "failed", problem: madeUp(kind) });
  }

  function fetchMore(doneBytes: number): void {
    if (doneBytes >= TOTAL_BYTES) return say({ state: "ready", version: NEWER });
    say({ state: "fetching", version: NEWER, doneBytes, totalBytes: TOTAL_BYTES });
    setTimeout(() => fetchMore(doneBytes + BYTES_PER_TICK), TICK_MS);
  }

  return {
    state: async () => updates.get(),
    onChange: updates.onChange,
    look: async () => {
      say({ state: "looking" });
      setTimeout(answer, LOOK_MS);
    },
    restart: async () => {
      say({ state: "restarting", version: NEWER });
      const problem = madeUp("other");
      if (update === "update-stuck") say({ state: "by-hand", version: NEWER, problem });
    },
    openPage: async () => undefined,
  };
}

function first(update: UpdateOptions["update"]): NewVersion {
  if (update === "update" || update === "update-stuck") return { state: "ready", version: NEWER };
  if (update === "update-by-hand") return { state: "by-hand", version: NEWER, problem: null };
  return { state: "unknown" };
}

function failureOf(update: UpdateOptions["update"]): Problem["kind"] | null {
  switch (update) {
    case "update-offline":
      return "offline";
    case "update-interrupted":
      return "interrupted";
    case "update-damaged":
      return "damaged";
    case "update-no-space":
      return "no-space";
    case "update-other":
      return "other";
    default:
      return null;
  }
}

const madeUp = (kind: Problem["kind"]): Problem => ({ kind, detail: "made up" });
