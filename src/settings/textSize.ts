import { stored } from "./stored";

export const TEXT_SIZES = ["small", "medium", "large", "largest"] as const;
export type TextSize = (typeof TEXT_SIZES)[number];

const USUAL: TextSize = "medium";

/** One step larger or smaller; the same size at either end. */
export function nextSize(size: TextSize, by: 1 | -1): TextSize {
  return TEXT_SIZES[TEXT_SIZES.indexOf(size) + by] ?? size;
}

export function toTextSize(found: string | null): TextSize {
  return TEXT_SIZES.find((size) => size === found) ?? USUAL;
}

export const textSize = stored("read-aloud.text-size", toTextSize);
