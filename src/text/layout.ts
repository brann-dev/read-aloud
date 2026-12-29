import type { Document } from "../backend/types";

/** A sentence and its place among all of them, which is how the backend knows it. */
export type Row = { index: number; text: string };

/** The document as it stands on the page. */
export type Layout = {
  /** The title, when the text begins with a line of its own that is one. Empty otherwise. */
  heading: Row[];
  paragraphs: Row[][];
};

export function layoutOf({ title, sentences }: Pick<Document, "title" | "sentences">): Layout {
  const paragraphs: Row[][] = [];
  let last: number | null = null;
  sentences.forEach(({ text, paragraph }, index) => {
    if (paragraph !== last) paragraphs.push([]);
    last = paragraph;
    paragraphs.at(-1)?.push({ index, text });
  });
  // A first line that stands alone above more text is the title, without the full stop it
  // may end in. It is shown once, large, and read like any other sentence. A text of one
  // line has no title: it is all text.
  const [first = [], ...rest] = paragraphs;
  const [only] = first;
  const standsAlone = first.length === 1 && rest.length > 0;
  if (standsAlone && only !== undefined && withoutEnd(only.text) === withoutEnd(title)) {
    return { heading: first, paragraphs: rest };
  }
  return { heading: [], paragraphs };
}

function withoutEnd(text: string): string {
  return text.replace(/[.:,;]+$/, "");
}

/**
 * Whether the title is only what the text begins with, as it is for a pasted text without a
 * line of its own for one. Said above the text it would be read twice.
 */
export function beginsWithTitle({ title, sentences }: Pick<Document, "title" | "sentences">): boolean {
  const start = withoutEnd(title.replace(/…$/, "")).trimEnd();
  let text = "";
  for (const sentence of sentences) {
    if (text.length >= start.length) break;
    text += text === "" ? sentence.text : ` ${sentence.text}`;
  }
  return start !== "" && text.startsWith(start);
}
