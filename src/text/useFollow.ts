import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";

import type { TextSize } from "../settings/textSize";
import {
  distanceToFollow,
  distanceToPlace,
  HANDS_OFF_MS,
  isOutOfView,
  markToFollow,
} from "./follow";
import type { Span } from "./follow";
import { sentenceElement } from "./sentenceElement";

/** A smooth scroll of our own is over by then, also where the browser does not say so. */
const OWN_SCROLL_MS = 1000;
/** Kept free at the edges of the view, where the text fades out. */
const EDGE = { top: 24, bottom: 40 };

type Parts = {
  text: RefObject<HTMLElement | null>;
  /** What the text is scrolled in. */
  view: RefObject<HTMLElement | null>;
};

/** What to keep in view, the part of the window that is free for it, and one line of text. */
type Seen = { mark: Span; view: Span; lineHeight: number };

/** The functions stay the same from one render to the next. */
export type Follow = {
  /** The person has scrolled what is being spoken out of view. */
  away: boolean;
  /** Goes to the sentence being spoken, whatever was scrolled before. */
  goBack: () => void;
  /** The person asked for another place in the text: the next one is followed at once. */
  expectJump: () => void;
  /** Another word is being spoken: in a sentence taller than the view, that is what to follow. */
  onWord: () => void;
};

/**
 * Keeps the sentence being spoken in view. The page stays still while the voice goes down
 * it, and is left alone for a few seconds after somebody has scrolled it by hand.
 *
 * `shown` names the text that is on the page. A new one begins at the voice's place, without
 * a journey through everything before it.
 */
export function useFollow(
  { text, view }: Parts,
  shown: string,
  sentence: number | null,
  size: TextSize,
): Follow {
  const [away, setAway] = useState(false);
  const isAway = useRef(false);
  const followed = useRef(sentence);
  const arrivedAt = useRef<string | null>(null);
  const scrolledAt = useRef(-Infinity);
  const ownScrollUntil = useRef(-Infinity);

  // Before every other effect, so that a word of the new sentence is not looked up in the last.
  useLayoutEffect(() => {
    followed.current = sentence;
  }, [sentence]);

  const tellAway = useCallback((next: boolean): void => {
    isAway.current = next;
    setAway(next);
  }, []);

  const look = useCallback((): Seen | null => {
    const element =
      followed.current === null ? null : sentenceElement(text.current, followed.current);
    const window = view.current?.getBoundingClientRect();
    if (element === null || window === undefined) return null;
    const free = { top: window.top + EDGE.top, bottom: window.bottom - EDGE.bottom };
    const word = element.querySelector("[data-word]")?.getBoundingClientRect() ?? null;
    // "normal" in a browser that gives no number: the page then stops between two lines.
    const lineHeight = Number.parseFloat(getComputedStyle(element).lineHeight) || 0;
    const mark = markToFollow(element.getBoundingClientRect(), word, free);
    return { mark, view: free, lineHeight };
  }, [text, view]);

  const scrollBy = useCallback(
    (distance: number, atOnce: boolean): void => {
      const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      ownScrollUntil.current = performance.now() + OWN_SCROLL_MS;
      view.current?.scrollBy({ top: distance, behavior: atOnce || still ? "instant" : "smooth" });
      tellAway(false);
    },
    [view, tellAway],
  );

  const follow = useCallback((): void => {
    const seen = look();
    if (seen === null) return tellAway(false);
    const arriving = arrivedAt.current !== shown;
    arrivedAt.current = shown;
    if (arriving) scrolledAt.current = -Infinity;
    const distance = distanceToFollow(seen.mark, seen.view, seen.lineHeight);
    if (distance !== null && performance.now() - scrolledAt.current >= HANDS_OFF_MS) {
      return scrollBy(distance, arriving);
    }
    tellAway(isOutOfView(seen.mark, seen.view));
  }, [look, scrollBy, shown, tellAway]);

  // Another sentence, or the same one somewhere else because the text has another size.
  useEffect(follow, [follow, sentence, size]);

  useEffect(() => {
    const scroller = view.current;
    if (scroller === null) return undefined;
    const byHand = (): void => {
      scrolledAt.current = performance.now();
      ownScrollUntil.current = -Infinity;
    };
    const onScroll = (): void => {
      // The scroll bar, the keyboard and a finger's momentum all end up here, and so does
      // the page's own following, which must not count as somebody's hand.
      if (performance.now() < ownScrollUntil.current) return;
      byHand();
      const seen = look();
      tellAway(seen !== null && isOutOfView(seen.mark, seen.view));
    };
    const onScrollEnd = (): void => {
      ownScrollUntil.current = -Infinity;
    };
    scroller.addEventListener("wheel", byHand, { passive: true });
    scroller.addEventListener("touchmove", byHand, { passive: true });
    scroller.addEventListener("scroll", onScroll, { passive: true });
    scroller.addEventListener("scrollend", onScrollEnd);
    return () => {
      scroller.removeEventListener("wheel", byHand);
      scroller.removeEventListener("touchmove", byHand);
      scroller.removeEventListener("scroll", onScroll);
      scroller.removeEventListener("scrollend", onScrollEnd);
    };
    // Every text is scrolled in an element of its own.
  }, [look, shown, tellAway, view]);

  const goBack = useCallback((): void => {
    scrolledAt.current = -Infinity;
    const seen = look();
    if (seen !== null) scrollBy(distanceToPlace(seen.mark, seen.view, seen.lineHeight), false);
  }, [look, scrollBy]);

  const expectJump = useCallback((): void => {
    scrolledAt.current = -Infinity;
    tellAway(false);
  }, [tellAway]);

  const onWord = useCallback((): void => {
    // Somebody who has scrolled away is brought back by the next sentence, not half-way
    // through this one.
    if (!isAway.current) follow();
  }, [follow]);

  return { away, goBack, expectJump, onWord };
}
