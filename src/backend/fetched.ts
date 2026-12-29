import type { Setup } from "./types";

/** How much of the voices is here, from 0 to 1. */
export function fetchedShare({ doneBytes, totalBytes }: { doneBytes: number; totalBytes: number }): number {
  // A download that could not even be started has no size.
  return totalBytes > 0 ? Math.min(1, doneBytes / totalBytes) : 0;
}

/**
 * Whether there is still something to download. At every start the voices that are here
 * already are opened, which takes a moment and is sent as a download that has everything:
 * nothing a person has to be told of.
 */
export function stillFetching(setup: Setup): boolean {
  if (setup.state === "needed") return true;
  return setup.state === "downloading" && fetchedShare(setup) < 1;
}
