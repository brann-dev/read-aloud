import { useSyncExternalStore } from "react";

/** The width below which one region shows at a time. The stylesheets say the same number. */
const NARROW = "(max-width: 760px)";

function subscribe(onChange: () => void): () => void {
  const query = window.matchMedia(NARROW);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}

export function isNarrow(): boolean {
  return window.matchMedia(NARROW).matches;
}

/** Whether the library and the text take turns in the window, as on a phone. */
export function useNarrow(): boolean {
  return useSyncExternalStore(subscribe, isNarrow);
}
