/** The top and bottom edge of something, in the window's own pixels. */
export type Span = { top: number; bottom: number };

/** How long the page is left alone after a person has scrolled it. */
export const HANDS_OFF_MS = 5000;

/**
 * How far to scroll so that the page follows the voice: null while `mark` is in view,
 * otherwise the distance that puts its top a third of the way down, or higher when it
 * would not fit under that.
 */
export function distanceToFollow(mark: Span, view: Span): number | null {
  if (mark.top >= view.top && mark.bottom <= view.bottom) return null;
  return distanceToPlace(mark, view);
}

export function distanceToPlace(mark: Span, view: Span): number {
  const height = view.bottom - view.top;
  const room = Math.max(0, height - (mark.bottom - mark.top));
  return mark.top - view.top - Math.min(height / 3, room);
}

/** The sentence is what the page follows; one taller than the view is followed by its word. */
export function markToFollow(sentence: Span, word: Span | null, view: Span): Span {
  const fits = sentence.bottom - sentence.top <= view.bottom - view.top;
  return fits || word === null ? sentence : word;
}
