import type { Entry } from "../backend/types";

/**
 * As the column lists them: what was added last comes first. The backend puts what was
 * opened last before the rest, and in a list that stands beside the text an entry would then
 * jump to the top under the hand that has just pressed it.
 */
export function inOrder(entries: readonly Entry[]): Entry[] {
  // Files that were dropped together keep the backend's order: sorting leaves equals alone.
  return entries.toSorted((one, other) => other.addedAt - one.addedAt);
}

type Ready = Extract<Entry, { state: "ready" }>;

/** What to offer at the end of `id`: the one below it that is not finished, or else the first. */
export function nextToHear(entries: readonly Entry[], id: number): Ready | null {
  const list = inOrder(entries);
  const here = list.findIndex((entry) => entry.id === id);
  return [...list.slice(here + 1), ...list.slice(0, Math.max(0, here))].find(isUnheard) ?? null;
}

function isUnheard(entry: Entry): entry is Ready {
  return entry.state === "ready" && entry.progress.state !== "finished";
}
