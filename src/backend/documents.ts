/** The texts themselves, a chapter at a time, kept as long as somebody may go back to them. */
import { queryOptions } from "@tanstack/react-query";

import type { Backend, Document } from "./types";

const KEPT_MS = 10 * 60_000;

/** Every chapter of a document that was looked at is under `documentKey(id)`. */
export function documentKey(id: number, ...chapter: [] | [number]) {
  return ["document", id, ...chapter] as const;
}

/**
 * The sentences of one chapter. They never change, so they are asked for once. The place and
 * the title in the answer do: take those from `Playback`, `Reading` and the library's entry.
 */
export function documentQuery(backend: Backend, id: number, chapter: number) {
  return queryOptions({
    queryKey: documentKey(id, chapter),
    queryFn: () => backend.view(id, chapter),
    gcTime: KEPT_MS,
    // From one chapter to the next the page does not go blank. Another document's text is
    // never shown in the place of this one's.
    placeholderData: (before: Document | undefined) => (before?.id === id ? before : undefined),
  });
}
