import type { Sentence, Speed, Word } from "./types";

/** What the Rust side guesses with too. */
const ESTIMATED_MS_PER_CHARACTER = 57;
const LONGEST_TITLE = 60;

const sentenceBreaks = new Intl.Segmenter("en", { granularity: "sentence" });
const wordBreaks = new Intl.Segmenter("en", { granularity: "word" });

/** Plain text as sentences, as the Rust side does it: a blank line ends a paragraph. */
export function splitText(text: string): Sentence[] {
  const sentences: Sentence[] = [];
  const paragraphs = text.split(/\n\s*\n/).filter((paragraph) => paragraph.trim() !== "");
  paragraphs.forEach((content, paragraph) => {
    for (const { segment } of sentenceBreaks.segment(content.replace(/\s+/g, " "))) {
      const sentence = segment.trim();
      if (sentence === "") continue;
      const estimatedMs = sentence.length * ESTIMATED_MS_PER_CHARACTER;
      sentences.push({ text: sentence, paragraph, estimatedMs });
    }
  });
  return sentences;
}

/** The first line, without the full stop it may end in. */
export function titleOf(text: string): string {
  const [firstLine = ""] = text.trim().split("\n");
  if (firstLine.length <= LONGEST_TITLE) return firstLine.trim().replace(/[.:,;]+$/, "");
  const cut = firstLine.slice(0, LONGEST_TITLE);
  return `${cut.slice(0, cut.lastIndexOf(" "))}…`;
}

/** Made-up times for the words of a sentence: a longer word takes longer, a comma is a breath. */
export function sayWords(sentence: string, speed: Speed = 1): { words: Word[]; durationMs: number } {
  const words: Word[] = [];
  let now = 60 / speed;
  for (const { segment, index, isWordLike } of wordBreaks.segment(sentence)) {
    if (isWordLike === true) {
      const startMs = now;
      now += (90 + segment.length * 45) / speed;
      words.push({ start: index, end: index + segment.length, startMs, endMs: now });
    } else if (/[,;:]/.test(segment)) {
      now += 180 / speed;
    }
  }
  return { words, durationMs: now + 320 / speed };
}
