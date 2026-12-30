/** The person's own words, made up. They change nothing in what is said: nothing is said at all. */
import { observable } from "./observable";
import type { OwnWord, OwnWords, Problem } from "./types";

export type WordsOptions = {
  /** Some are in the list already. */
  ownWords: boolean;
};

const SOME: OwnWord[] = [
  { word: "Nguyen", said: "win" },
  { word: "Saoirse", said: "SUR-sha" },
  { word: "SQL", said: "ess cue ell" },
];

/** `say` is what plays a sample, and tells of it. */
export function createOwnWords(
  { ownWords }: WordsOptions,
  say: (said: string) => Promise<void> | void,
): OwnWords {
  const words = observable<OwnWord[]>(ownWords ? SOME : []);
  const change = (next: OwnWord[]): void =>
    words.set(next.toSorted((one, other) => one.word.localeCompare(other.word)));

  return {
    state: async () => words.get(),
    onChange: words.onChange,
    set: async (own, before) => {
      const [word, said] = [own.word.trim(), own.said.trim()];
      if (!/[\p{L}\p{N}]/u.test(word)) throw refused("no-word");
      if (!isSpelling(said)) throw refused("no-spelling");
      const others = words.get().filter((one) => one.word !== word && one.word !== before);
      change([...others, { word, said }]);
    },
    forget: async (word) => change(words.get().filter((one) => one.word !== word)),
    hear: async (said) => {
      if (!isSpelling(said)) throw refused("no-spelling");
      await say(said);
    },
  };
}

const isSpelling = (said: string): boolean => /[a-z]/i.test(said) && /^[a-z' ’-]*$/i.test(said);
const refused = (kind: Problem["kind"]): Problem => ({ kind, detail: `made up: ${kind}` });
