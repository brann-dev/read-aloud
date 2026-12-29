import type { Library, Reading } from "../backend/types";

/** The document the app shows when nobody has chosen one: what is read, or was opened last. */
export function startingDocument(library: Library, reading: Reading | null): number | null {
  const isThere = (id: number | null | undefined): boolean =>
    library.entries.some((entry) => entry.id === id && entry.state === "ready");
  if (isThere(reading?.id)) return reading?.id ?? null;
  return isThere(library.lastOpened) ? library.lastOpened : null;
}
