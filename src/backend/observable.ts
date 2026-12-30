import type { Unsubscribe } from "./types";

/** A state that says so when it changes. */
export function observable<State>(initial: State) {
  let state = initial;
  const listeners = new Set<(state: State) => void>();
  return {
    get: () => state,
    set: (next: State): void => {
      state = next;
      for (const listener of listeners) listener(next);
    },
    onChange: (listener: (state: State) => void): Unsubscribe => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}
