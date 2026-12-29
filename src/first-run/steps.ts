/**
 * The first run, one page after the other. A step that is put in between gets its route in
 * `router.tsx` and its place here. After the last one comes the library, which asks for
 * something to hear while it is empty.
 */
const STEPS = ["/welcome", "/voice"] as const;

export type Step = (typeof STEPS)[number];

export function stepAfter(step: Step): Step | "/library" {
  return STEPS[STEPS.indexOf(step) + 1] ?? "/library";
}

export function isFirstRun(path: string): boolean {
  return STEPS.some((step) => step === path);
}
