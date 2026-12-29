import { useState } from "react";

export const TEXT_SIZES = ["small", "medium", "large", "largest"] as const;
export type TextSize = (typeof TEXT_SIZES)[number];

const STORED_AS = "read-aloud.text-size";
const USUAL: TextSize = "medium";

/** One step larger or smaller; the same size at either end. */
export function nextSize(size: TextSize, by: 1 | -1): TextSize {
  return TEXT_SIZES[TEXT_SIZES.indexOf(size) + by] ?? size;
}

export function toTextSize(stored: string | null): TextSize {
  return TEXT_SIZES.find((size) => size === stored) ?? USUAL;
}

function load(): TextSize {
  try {
    return toTextSize(localStorage.getItem(STORED_AS));
  } catch {
    // Storage can be switched off in a browser. The size then lasts as long as the window.
    return USUAL;
  }
}

function save(size: TextSize): void {
  try {
    localStorage.setItem(STORED_AS, size);
  } catch {
    // As above: nothing a person could do about it, and nothing they need to know.
  }
}

export function useTextSize(): [TextSize, (size: TextSize) => void] {
  const [size, setSize] = useState(load);
  const change = (next: TextSize): void => {
    setSize(next);
    save(next);
  };
  return [size, change];
}
