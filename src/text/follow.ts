/** The top and bottom edge of something, in the window's own pixels. */
export type Span = { top: number; bottom: number };

/** How long the page is left alone after a person has scrolled it. */
export const HANDS_OFF_MS = 5000;

/**
 * How far to scroll so that the page follows the voice: null while `mark` is in view,
 * otherwise as `distanceToPlace` has it.
 */
export function distanceToFollow(mark: Span, view: Span, lineHeight: number): number | null {
  if (mark.top >= view.top && mark.bottom <= view.bottom) return null;
  return distanceToPlace(mark, view, lineHeight);
}

/**
 * The distance that puts the top of `mark` about a third of the way down, or higher when it
 * would not fit under that. A whole number of lines stays above it, so that the first of
 * them is not cut through at the edge of the view.
 */
export function distanceToPlace(mark: Span, view: Span, lineHeight: number): number {
  const height = view.bottom - view.top;
  const room = Math.max(0, height - (mark.bottom - mark.top));
  const above = Math.min(height / 3, room);
  const whole = lineHeight > 0 ? Math.floor(above / lineHeight) * lineHeight : above;
  return mark.top - view.top - whole;
}

/** Whether none of `mark` is on the screen. */
export function isOutOfView(mark: Span, view: Span): boolean {
  return mark.bottom <= view.top || mark.top >= view.bottom;
}

/** The sentence is what the page follows; one taller than the view is followed by its word. */
export function markToFollow(sentence: Span, word: Span | null, view: Span): Span {
  const fits = sentence.bottom - sentence.top <= view.bottom - view.top;
  return fits || word === null ? sentence : word;
}
