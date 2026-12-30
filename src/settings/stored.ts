import { useSyncExternalStore } from "react";

export type Stored<Value extends string> = {
  read: () => Value;
  write: (value: Value) => void;
  /** The value, and drawn again when it changes, from wherever that was done. */
  use: () => Value;
};

/** A choice that is kept on this device. `parse` makes something of whatever was found. */
export function stored<Value extends string>(
  key: string,
  parse: (found: string | null) => Value,
): Stored<Value> {
  const listeners = new Set<() => void>();
  // Storage can be switched off in a browser. The choice then lasts as long as the window:
  // nothing a person could do about it, and nothing they need to know.
  let unkept: string | null = null;

  function read(): Value {
    try {
      return parse(localStorage.getItem(key));
    } catch {
      return parse(unkept);
    }
  }

  function subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }

  return {
    read,
    write: (value) => {
      try {
        localStorage.setItem(key, value);
      } catch {
        unkept = value;
      }
      for (const listener of listeners) listener();
    },
    use: () => useSyncExternalStore(subscribe, read),
  };
}
