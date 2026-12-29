/**
 * The first run, one page after the other. A step that is put in between gets its route in
 * `router.tsx` and its place here. The last one is the library, which asks for something to
 * hear while it is empty.
 */
const STEPS = ["/welcome", "/library"] as const;

export type Step = (typeof STEPS)[number];

export function stepAfter(step: Step): Step {
  return STEPS[STEPS.indexOf(step) + 1] ?? "/library";
}
