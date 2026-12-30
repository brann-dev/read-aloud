/**
 * The sound of a document, as the computer makes it for a phone: whole files of some seconds
 * each, one after another. The Rust side of the types is in `src-tauri/src/phones/pieces`.
 */
import type { Place, Word } from "../backend/types";

/** A piece before anybody has spoken it. No piece goes over the end of a chapter. */
export type Piece = {
  /** Its sound is at `/audio/ID`. */
  id: string;
  chapter: number;
  /** Its first sentence, counted in the chapter, and how many there are. */
  first: number;
  count: number;
  /** The sentences in it that begin a paragraph, counted in the chapter. */
  paragraphs: number[];
  /** A guess, at normal speed. */
  estimatedMs: number;
};

/** When everything in a piece is said, counted from its start. */
export type Times = {
  durationMs: number;
  /** One for each sentence. One without a sound has a length of 0. */
  sentences: { startMs: number; durationMs: number; words: Word[] }[];
};

/** Which piece a sentence is in, or -1 when there is no such sentence. */
export function pieceAt(pieces: readonly Piece[], { chapter, sentence }: Place): number {
  return pieces.findIndex(
    (piece) =>
      piece.chapter === chapter && sentence >= piece.first && sentence < piece.first + piece.count,
  );
}

/** The start of the paragraph after `from`, or null in the last one. */
export function nextParagraph(pieces: readonly Piece[], from: Place): Place | null {
  return paragraphs(pieces).find((start) => isAfter(start, from)) ?? null;
}

/** From inside a paragraph its start; from its start the one before, or null in the first. */
export function lastParagraph(pieces: readonly Piece[], from: Place): Place | null {
  return paragraphs(pieces).findLast((start) => isAfter(from, start)) ?? null;
}

function paragraphs(pieces: readonly Piece[]): Place[] {
  return pieces.flatMap(({ chapter, paragraphs: starts }) =>
    starts.map((sentence) => ({ chapter, sentence })),
  );
}

function isAfter(one: Place, other: Place): boolean {
  return one.chapter === other.chapter
    ? one.sentence > other.sentence
    : one.chapter > other.chapter;
}

/** Where a place is in the whole document, and how long that is: guesses at normal speed. */
export function whereabouts(
  pieces: readonly Piece[],
  place: Place,
): { beforeMs: number; wholeMs: number } {
  const at = pieceAt(pieces, place);
  const length = (some: readonly Piece[]): number =>
    some.reduce((sum, { estimatedMs }) => sum + estimatedMs, 0);
  const piece = pieces[at];
  const into =
    piece === undefined ? 0 : (piece.estimatedMs * (place.sentence - piece.first)) / piece.count;
  return { beforeMs: length(pieces.slice(0, Math.max(0, at))) + into, wholeMs: length(pieces) };
}
