import type { Document } from "../backend/types";

/** A sentence and its place among all of them, which is how the backend knows it. */
export type Row = { index: number; text: string };

/** The document as it stands on the page. */
export type Layout = {
  /** The title, when the text begins with a line of its own that is one. Empty otherwise. */
  heading: Row[];
  paragraphs: Row[][];
};

type Text = Pick<Document, "title" | "sentences"> & Partial<Pick<Document, "headings">>;

export function layoutOf({ title, sentences, headings = [] }: Text): Layout {
  const paragraphs: Row[][] = [];
  let last: number | null = null;
  sentences.forEach(({ text, paragraph }, index) => {
    if (paragraph !== last) paragraphs.push([]);
    last = paragraph;
    paragraphs.at(-1)?.push({ index, text });
  });
  // A first line that stands alone above more text is the title, without the full stop it
  // may end in. It is shown once, large, and read like any other sentence. A text of one
  // line has no title: it is all text. Where the document says itself that the line is a
  // heading, it may be of several sentences ("Chapter 4. The Stairs"), or all in capitals.
  const [first = [], ...rest] = paragraphs;
  if (rest.length === 0) return { heading: [], paragraphs };
  const line = withoutEnd(first.map(({ text }) => text).join(" "));
  const isTitle = headings.includes(sentences[0]?.paragraph ?? 0)
    ? line.toLowerCase() === withoutEnd(title).toLowerCase()
    : first.length === 1 && line === withoutEnd(title);
  return isTitle ? { heading: first, paragraphs: rest } : { heading: [], paragraphs };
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
  const goesOn = /[\p{L}\p{N}]/u.test(text.charAt(start.length));
  return start !== "" && text.startsWith(start) && !goesOn;
}
