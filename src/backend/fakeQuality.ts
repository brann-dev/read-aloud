/** The sets of voices, made up: nothing is downloaded, and nothing sounds otherwise. */
import { observable } from "./observable";
import { LEVELS } from "./types";
import type { Keeps, Level, LevelId, Problem, Quality, QualityChooser, Unsubscribe, Voice } from "./types";

/**
 * As `?fake=` names them. Of Standard in full detail, "better": it is in use; it is here and not in
 * use; it is on its way, was stopped, and does not keep up. A slow computer keeps up with the first
 * one only just. And why it cannot be had, or not be removed. "storyteller" is in use, or on its way.
 */
export const QUALITY_STATES = [
  "storyteller-coming",
  "storyteller",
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

const BYTES: Record<LevelId, number> = {
  standard: 98_627_935,
  storyteller: 67_868_585,
  better: 325_532_171,
};

const voice = (id: string, name: string, accent: Voice["accent"], speaker: Voice["speaker"]): Voice => ({
  id,
  name,
  accent,
  speaker,
});

const PHONON = [
  voice("ph_edwin", "Edwin", "british", "man"),
  voice("ph_hadley", "Hadley", "american", "woman"),
  voice("ph_reuben", "Reuben", "british", "man"),
  voice("ph_everly", "Everly", "american", "woman"),
  voice("ph_miles", "Miles", "american", "man"),
  voice("ph_bryony", "Bryony", "british", "woman"),
  voice("ph_preston", "Preston", "american", "man"),
  voice("ph_imogen", "Imogen", "british", "woman"),
  voice("ph_hugh", "Hugh", "british", "man"),
  voice("ph_harper", "Harper", "american", "woman"),
  voice("ph_sterling", "Sterling", "american", "man"),
  voice("ph_tilly", "Tilly", "british", "woman"),
];

/** Of Standard, in both its sets. */
const KOKORO = [
  voice("af_heart", "Heart", "american", "woman"),
  voice("bf_emma", "Emma", "british", "woman"),
  voice("am_michael", "Michael", "american", "man"),
  voice("af_bella", "Bella", "american", "woman"),
  voice("bm_george", "George", "british", "man"),
  voice("af_nicole", "Nicole", "american", "woman"),
  voice("am_fenrir", "Fenrir", "american", "man"),
  voice("bf_isabella", "Isabella", "british", "woman"),
  voice("am_puck", "Puck", "american", "man"),
  voice("bm_fable", "Fable", "british", "man"),
  voice("af_sarah", "Sarah", "american", "woman"),
  voice("bm_lewis", "Lewis", "british", "man"),
];

export const VOICES: Record<LevelId, Voice[]> = {
  standard: KOKORO,
  storyteller: PHONON,
  better: KOKORO,
};
const TICK_MS = 100;
const TICKS = 80;
const READY_MS = 1200;
const FIND_MS = 1500;

type Player = {
  sample: (id: string) => void;
  speakAnew: () => void;
  voice: () => string;
  setVoice: (id: string) => void;
  onVoice: (listener: (id: string) => void) => Unsubscribe;
};

export function createQuality(
  { quality: asked, slowComputer }: QualityOptions,
  player: Player,
): QualityChooser {
  /** The voices that were chosen, the last one first. */
  let chosen = [player.voice()];
  const quality = observable<Quality>(begun());
  let timer: ReturnType<typeof setInterval> | undefined;

  function begun(): Quality {
    const isUsed = (id: LevelId): boolean =>
      id === "better"
        ? asked === "better" || asked === "better-behind" || asked === "better-needed"
        : asked === id;
    const made = (id: LevelId): Level => {
      const known = { id, bytes: BYTES[id], voices: VOICES[id], voice: "", marksWords: true, keepsUp: null };
      const doneBytes = Math.round(BYTES[id] * 0.368);
      if (id === LEVELS[0] || isUsed(id) || asked === `${id}-here`) return { ...known, state: "here" };
      if (asked === `${id}-coming`) return { ...known, state: "fetching", doneBytes };
      if (asked === `${id}-stopped`) return { ...known, state: "stopped", doneBytes, problem: null };
      return { ...known, state: "absent" };
    };
    return withReaders({
      levels: LEVELS.map(made),
      using: LEVELS.find(isUsed) ?? LEVELS[0],
      next: LEVELS.find((id) => asked === `${id}-coming`) ?? null,
      goBackTo: asked === "better-behind" ? LEVELS[0] : null,
    });
  }

  /** Each set has the voice that was chosen in it, or else one like the last one. */
  function withReaders(told: Quality): Quality {
    const last = LEVELS.flatMap((id) => VOICES[id]).find(({ id }) => id === chosen[0]);
    const reader = (voices: Voice[]): string => {
      const before = chosen.find((id) => voices.some((one) => one.id === id));
      const alike = voices.find(
        ({ accent, speaker }) => accent === last?.accent && speaker === last.speaker,
      );
      return before ?? (alike ?? voices[0])?.id ?? "";
    };
    return { ...told, levels: told.levels.map((one) => ({ ...one, voice: reader(one.voices) })) };
  }

  const level = (id: LevelId): Level => {
    const found = quality.get().levels.find((one) => one.id === id);
    if (found === undefined) throw problem("other", `there is no level ${id}`);
    return found;
  };

  function put(id: LevelId, state: object, more: Partial<Quality> = {}): void {
    const levels = quality.get().levels.map((one) => {
      const { bytes, voices, voice, marksWords, keepsUp } = one;
      return one.id === id
        ? ({ id, bytes, voices, voice, marksWords, keepsUp, ...state } as Level)
        : one;
    });
    quality.set({ ...quality.get(), levels, ...more });
  }

  function use(id: LevelId): void {
    const { voice } = level(id);
    quality.set({ ...quality.get(), using: id, next: null, goBackTo: null });
    if (voice === player.voice()) player.speakAnew();
    else player.setVoice(voice);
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
      !slowComputer ? "well" : id === "better" ? "not" : "just";
    const levels = quality.get().levels.map((one) => {
      const measured = one.id === using || one.keepsUp?.measured === true;
      return { ...one, keepsUp: { normal: keeps(one.id), double: keeps(one.id), measured } };
    });
    quality.set({ ...quality.get(), levels });
  }

  player.onVoice((id) => {
    chosen = [id, ...chosen.filter((other) => other !== id)];
    quality.set(withReaders(quality.get()));
  });
  player.setVoice(level(quality.get().using).voice);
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
    sample: async (id, voice) => player.sample(voice === undefined ? id : `${id}/${voice}`),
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
