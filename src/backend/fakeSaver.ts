/** Saving as MP3, made up: nothing is written, and a chapter is there in a moment. */
import type { createLibrary } from "./fakeLibrary";
import { observable } from "./observable";
import type { Entry, Problem, Saver, Saving, SavingPlan } from "./types";

/**
 * As `?fake=` names what is under way from the start: a book with another text behind it; the
 * book, stopped; it is there; and the disk is full.
 */
export const SAVING_STATES = ["saving", "saving-stopped", "saving-done", "saving-full"] as const;
/**
 * And what is in the folder already: some of the files, all of them, those of another voice,
 * something else of the same name; or the folder is not there.
 */
export const SAVING_FOLDERS = [
  "there-some",
  "there-all",
  "there-other-voice",
  "there-something-else",
  "there-no-folder",
] as const;

export type SaverOptions = {
  /** The screens are on a phone: nothing is saved there. */
  phone: boolean;
  savings: (typeof SAVING_STATES)[number] | null;
  saveFolder: (typeof SAVING_FOLDERS)[number] | null;
};

const TICK_MS = 250;
/** How much sound is made in a second: a book takes minutes and not hours. */
const TIMES_AS_FAST = 400;
const BYTES_PER_SECOND = 12_000;
const MUSIC = { name: "Music", path: "/home/ruth/Music" };
const STICK = { name: "WALKMAN", path: "/run/media/ruth/WALKMAN" };

/** What it needs of the library. */
type Shelf = Pick<ReturnType<typeof createLibrary>, "chapters" | "state" | "onChange">;

export function createSaver(options: SaverOptions, library: Shelf, voice: () => string): Saver {
  let folder = MUSIC;
  let there = options.saveFolder;
  const savings = observable<Saving[]>(begun());
  setInterval(tick, TICK_MS);
  library.onChange(({ entries }) => {
    const kept = savings.get().filter(({ id }) => entries.some((entry) => entry.id === id));
    if (kept.length < savings.get().length) savings.set(kept);
  });

  function entry(id: number): Extract<Entry, { state: "ready" }> {
    const found = library.state().entries.find((one) => one.id === id);
    if (found?.state !== "ready") throw problem("other", `there is no document ${id}`);
    return found;
  }

  /** The longest document and the one after it, in the state that was asked for. */
  function begun(): Saving[] {
    if (options.savings === null) return [];
    const ready = library.state().entries.flatMap((one) => (one.state === "ready" ? [one] : []));
    const [first, second] = ready.toSorted((one, other) => other.estimatedMs - one.estimatedMs);
    if (first === undefined || second === undefined) return [];
    const chapters = library.chapters(first.id).length;
    const book = { id: first.id, title: first.title, chapters };
    const wholeMs = first.estimatedMs;
    switch (options.savings) {
      case "saving": {
        const leftMs = 4 * 60 * 60_000;
        const doneMs = Math.round(wholeMs * 0.03);
        return [
          { ...book, done: 2, state: "running", chapter: 2, doneMs, wholeMs, leftMs },
          { id: second.id, title: second.title, chapters: 1, done: 0, state: "waiting" },
        ];
      }
      case "saving-stopped":
        return [{ ...book, done: Math.min(12, chapters - 1), state: "stopped" }];
      case "saving-done":
        return [{ ...book, done: chapters, state: "finished", audioMs: wholeMs }];
      case "saving-full":
        return [{ ...book, done: 40, state: "failed", problem: problem("no-space", "made up") }];
    }
  }

  function change(id: number, next: (saving: Saving) => Saving): void {
    if (!savings.get().some((saving) => saving.id === id)) {
      throw problem("other", `document ${id} is not being saved`);
    }
    savings.set(savings.get().map((saving) => (saving.id === id ? next(saving) : saving)));
  }

  /** The first that is not done goes on, unless it is one that stands still to be looked at. */
  function tick(): void {
    if (options.savings === "saving") return;
    const saving = savings.get().find(({ state }) => state === "running" || state === "waiting");
    if (saving === undefined) return;
    const { id, title, chapters } = saving;
    const wholeMs = entry(id).estimatedMs;
    const perChapter = wholeMs / chapters;
    const before = saving.state === "running" ? saving.doneMs : saving.done * perChapter;
    const doneMs = before + TICK_MS * TIMES_AS_FAST;
    const done = Math.min(chapters, Math.floor(doneMs / perChapter));
    const book = { id, title, chapters, done };
    const leftMs = saving.state === "running" ? (wholeMs - doneMs) / TIMES_AS_FAST : null;
    change(id, () =>
      doneMs >= wholeMs
        ? { ...book, done: chapters, state: "finished", audioMs: wholeMs }
        : { ...book, state: "running", chapter: done, doneMs, wholeMs, leftMs },
    );
  }

  function plan(id: number): SavingPlan {
    const { title, estimatedMs } = entry(id);
    const chapters = library.chapters(id).length;
    const alreadyThere = there === "there-all" ? chapters : there === "there-some" ? Math.min(12, chapters) : 0;
    const refused =
      there === "there-something-else"
        ? problem("name-taken", "made up")
        : there === "there-no-folder"
          ? problem("folder-gone", "made up")
          : null;
    return {
      folder,
      name: chapters > 1 ? title : `${title}.mp3`,
      chapters,
      there: alreadyThere,
      replaces: there === "there-other-voice" ? { files: chapters, voices: ["bf_emma"], levels: ["standard"] } : null,
      voice: voice(),
      level: "standard",
      estimatedMs,
      bytes: Math.round((estimatedMs / 1000) * BYTES_PER_SECOND),
      takesMs: Math.round((estimatedMs * (1 - alreadyThere / chapters)) / 7),
      problem: refused,
    };
  }

  function want(id: number, done: number): void {
    const { title } = entry(id);
    const chapters = library.chapters(id).length;
    const others = savings.get().filter((saving) => saving.id !== id);
    savings.set([...others, { id, title, chapters, done, state: "waiting" }]);
  }

  return {
    state: async () => savings.get(),
    onChange: savings.onChange,
    plan: async (id) => plan(id),
    chooseFolder: async () => {
      folder = folder === MUSIC ? STICK : MUSIC;
      there = null;
      return true;
    },
    start: async (id) => {
      const { problem: refused, there: done } = plan(id);
      if (refused !== null) throw refused;
      want(id, done);
    },
    stop: async (id) =>
      change(id, ({ title, chapters, done }) => ({ id, title, chapters, done, state: "stopped" })),
    carryOn: async (id) => want(id, savings.get().find((saving) => saving.id === id)?.done ?? 0),
    dismiss: async (id) => savings.set(savings.get().filter((saving) => saving.id !== id)),
    show: async () => undefined,
    showPlanned: async () => undefined,
  };
}

function problem(kind: Problem["kind"], detail: string): Problem {
  return { kind, detail };
}
