import { useLayoutEffect, useState } from "react";
import type { RefObject } from "react";

import { sentenceElement } from "./sentenceElement";

export type Bar = { top: number; height: number };

/**
 * Where the bar in the margin goes: beside every line of the sentence being spoken. CSS
 * cannot say this, because a sentence is a run of text and not a box.
 */
export function useMarginBar(text: RefObject<HTMLElement | null>, sentence: number | null): Bar | null {
  const [bar, setBar] = useState<Bar | null>(null);

  useLayoutEffect(() => {
    const holder = text.current;
    const spoken = sentence === null ? null : sentenceElement(holder, sentence);
    if (holder === null || spoken === null) {
      setBar(null);
      return undefined;
    }
    const measure = (): void => {
      const box = spoken.getBoundingClientRect();
      setBar({ top: box.top - holder.getBoundingClientRect().top, height: box.height });
    };
    measure();
    // Another window width, text size or typeface moves the lines.
    const observer = new ResizeObserver(measure);
    observer.observe(holder);
    return () => observer.disconnect();
  }, [text, sentence]);

  return bar;
}
