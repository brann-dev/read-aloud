/** The sets of voices, made up: nothing is downloaded, and nothing sounds otherwise. */
import { observable } from "./observable";
import { LEVELS } from "./types";
import type {
  CardFit,
  Keeps,
  Level,
  LevelId,
  Problem,
  Quality,
  QualityChooser,
  Unsubscribe,
  Voice,
} from "./types";

/**
 * As `?fake=` names them. Of Standard in full detail, "better": it is in use; it is here and not in
 * use; it is on its way, was stopped, and does not keep up. A slow computer keeps up with the first
 * one only just. And why it cannot be had, or not be removed. "storyteller", "ming" and "qwen" are in use, or on
 * their way.
 */
export const QUALITY_STATES = [
  "ming-coming",
  "ming",
  "qwen-coming",
  "qwen",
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

/**
 * The graphics card, a good one where nothing is said: there is none, too small a one, one that may be too
 * slow, one that cannot be used, a system that is too old, or it is still looked at. "card-gone" and
 * "card-busy": Characters was chosen and cannot speak. "card-first": the voices in use are being got ready
 * whenever somebody waits, as if for the first time.
 */
export const CARD_STATES = [
  "no-card",
  "small-card",
  "slow-card",
  "broken-card",
  "old-system",
  "card-looking",
  "card-gone",
  "card-busy",
  "card-first",
] as const;

export type QualityOptions = {
  quality: (typeof QUALITY_STATES)[number] | null;
  slowComputer: boolean;
  card: (typeof CARD_STATES)[number] | null;
};

const BYTES: Record<LevelId, number> = {
  standard: 98_627_935,
  storyteller: 67_868_585,
  ming: 1_742_280_896,
  qwen: 2_695_186_240,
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

const MING = [
  voice("mg_george", "George", "british", "man"),
  voice("mg_emma", "Emma", "american", "woman"),
  voice("mg_charlotte", "Charlotte", "british", "woman"),
  voice("mg_james", "James", "american", "man"),
];

const QWEN = [
  voice("qw_arthur", "Arthur", "british", "man"),
  voice("qw_laurel", "Laurel", "american", "woman"),
  voice("qw_tom", "Tom", "british", "man"),
  voice("qw_nora", "Nora", "irish", "woman"),
  voice("qw_beatrice", "Beatrice", "british", "woman"),
  voice("qw_angus", "Angus", "scottish", "man"),
  voice("qw_maeve", "Maeve", "irish", "woman"),
  voice("qw_alfie", "Alfie", "british", "man"),
  voice("qw_bram", "Bram", "british", "man"),
];

export const VOICES: Record<LevelId, Voice[]> = {
  standard: KOKORO,
  storyteller: PHONON,
  ming: MING,
  qwen: QWEN,
  better: KOKORO,
};
/** What a set needs of a graphics card's memory. The others need none. */
const NEEDS_MB: Partial<Record<LevelId, number>> = { ming: 2_200, qwen: 4_500 };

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
  { quality: asked, slowComputer, card }: QualityOptions,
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
      const known = {
        ...{ id, bytes: BYTES[id], voices: VOICES[id], voice: "" },
        ...{ marksWords: true, keepsUp: null, card: cardFit(id, card) },
      };
      const doneBytes = Math.round(BYTES[id] * 0.368);
      const isChosen = id === "qwen" && (card === "card-gone" || card === "card-busy");
      if (id === LEVELS[0] || isUsed(id) || isChosen || asked === `${id}-here`) {
        return { ...known, state: "here" };
      }
      if (asked === `${id}-coming`) return { ...known, state: "fetching", doneBytes };
      if (asked === `${id}-stopped`) return { ...known, state: "stopped", doneBytes, problem: null };
      return { ...known, state: "absent" };
    };
    return withReaders({
      levels: LEVELS.map(made),
      using: LEVELS.find(isUsed) ?? LEVELS[0],
      next: LEVELS.find((id) => asked === `${id}-coming`) ?? null,
      goBackTo: asked === "better-behind" ? LEVELS[0] : null,
      gettingReady: card === "card-first" ? { level: LEVELS.find(isUsed) ?? LEVELS[0], first: true } : null,
      standsIn:
        card === "card-gone" || card === "card-busy"
          ? { level: "qwen", problem: problem(card === "card-gone" ? "no-card" : card, "made up") }
          : null,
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
      const { bytes, voices, voice, marksWords, keepsUp, card } = one;
      return one.id === id
        ? ({ id, bytes, voices, voice, marksWords, keepsUp, card, ...state } as Level)
        : one;
    });
    quality.set({ ...quality.get(), levels, ...more });
  }

  function use(id: LevelId): void {
    const { voice } = level(id);
    quality.set({ ...quality.get(), using: id, next: null, goBackTo: null, standsIn: null });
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
      if (one.card !== null && !measured) return one;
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
    stay: async () => quality.set({ ...quality.get(), goBackTo: null, standsIn: null }),
  };
}

function cardFit(id: LevelId, card: QualityOptions["card"]): CardFit | null {
  const needsMb = NEEDS_MB[id];
  if (needsMb === undefined) return null;
  const no = (why: Extract<CardFit, { fit: "no" }>["why"], hasMb: number | null = null): CardFit => ({
    ...{ fit: "no", why, needsMb, hasMb },
  });
  switch (card) {
    case "no-card":
      return no("no-card");
    case "small-card":
      return needsMb > 4096 ? no("too-little-memory", 4096) : { fit: "well" };
    case "broken-card":
      return no("cannot-start");
    case "old-system":
      return no("older-system");
    case "slow-card":
      return { fit: "perhaps" };
    case "card-looking":
      return { fit: "looking" };
    default:
      return { fit: "well" };
  }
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
