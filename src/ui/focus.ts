/**
 * Whether the keyboard is nowhere in particular, as it is after the control that had it is
 * gone. Only then may a page put it somewhere: a person who has moved it is left in peace.
 */
export function nothingHasFocus(): boolean {
  return document.activeElement === null || document.activeElement === document.body;
}
