import type { Document } from "../backend/types";

/** A sentence and its place among all of them, which is how the backend knows it. */
export type Row = { index: number; text: string };

/** The document as it stands on the page. */
export type Layout = {
  /** The title, when it is also the first thing spoken: then it is a sentence like the others. */
  heading: Row[];
  paragraphs: Row[][];
};

export function layoutOf({ title, sentences }: Document): Layout {
  const paragraphs: Row[][] = [];
  let last: number | null = null;
  sentences.forEach(({ text, paragraph }, index) => {
    if (paragraph !== last) paragraphs.push([]);
    last = paragraph;
    paragraphs.at(-1)?.push({ index, text });
  });
  // The title is usually the text's own first line, without the full stop it may end in.
  // Shown twice, it would be read once.
  const [first = [], ...rest] = paragraphs;
  const [only] = first;
  if (first.length === 1 && only !== undefined && withoutEnd(only.text) === withoutEnd(title)) {
    return { heading: first, paragraphs: rest };
  }
  return { heading: [], paragraphs };
}

function withoutEnd(text: string): string {
  return text.replace(/[.:,;]+$/, "");
}
