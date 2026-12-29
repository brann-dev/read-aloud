export type Duration = { hours: number; minutes: number; seconds: number };

/** Whole hours, minutes and seconds, rounded down. A negative length counts as none. */
export function splitDuration(ms: number): Duration {
  const total = Math.max(0, Math.floor(ms / 1000));
  return {
    hours: Math.floor(total / 3600),
    minutes: Math.floor((total % 3600) / 60),
    seconds: total % 60,
  };
}
