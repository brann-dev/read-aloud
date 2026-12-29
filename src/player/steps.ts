import type { Sentence } from "../backend/types";

export type Step = "back" | "forward" | "back-paragraph" | "forward-paragraph" | "first" | "last";

/** The sentence a step from `from` leads to, or null when there is none that way. */
export function stepFrom(
  sentences: readonly Sentence[],
  from: number,
  step: Step,
): number | null {
  const last = sentences.length - 1;
  switch (step) {
    case "back":
      return from > 0 ? from - 1 : null;
    case "forward":
      return from < last ? from + 1 : null;
    case "back-paragraph": {
      // From inside a paragraph to its start; from its start to the one before.
      const start = paragraphStart(sentences, from);
      if (start < from) return start;
      return from > 0 ? paragraphStart(sentences, from - 1) : null;
    }
    case "forward-paragraph": {
      const here = sentences[from]?.paragraph;
      const next = sentences.findIndex((s, index) => index > from && s.paragraph !== here);
      return next === -1 ? null : next;
    }
    case "first":
      return last >= 0 ? 0 : null;
    case "last":
      return last >= 0 ? last : null;
  }
}

function paragraphStart(sentences: readonly Sentence[], from: number): number {
  let start = from;
  while (start > 0 && sentences[start - 1]?.paragraph === sentences[from]?.paragraph) start -= 1;
  return start;
}
