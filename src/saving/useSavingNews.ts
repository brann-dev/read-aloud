import { useEffect, useRef } from "react";

import type { Saving } from "../backend/types";
import { useAnnounce } from "../ui/announcer";
import { words } from "../words";

/** So long nothing more is said of one that goes on. */
const QUIET_MS = 60_000;

type Heard = {
  state: Saving["state"];
  /** How many quarters of it had been saved when it was last looked at. */
  quarters: number;
  /** When something was last said of it, by `performance.now()`. */
  toldAt: number;
};

/**
 * Tells a screen reader what becomes of what is saved: each quarter, once a minute at most, and
 * how it ends. What was so when the window opened is not news.
 */
export function useSavingNews(savings: readonly Saving[]): void {
  const announce = useAnnounce();
  const heard = useRef<ReadonlyMap<number, Heard> | null>(null);

  useEffect(() => {
    const now = performance.now();
    const before = heard.current;
    heard.current = new Map(
      savings.map((saving) => {
        const last = before?.get(saving.id) ?? { state: "waiting", quarters: 0, toldAt: now };
        const says = before === null ? null : newsOf(saving, last, now);
        if (says !== null) announce(says);
        const next: Heard = {
          state: saving.state,
          quarters: quartersOf(saving) ?? last.quarters,
          toldAt: says === null ? last.toldAt : now,
        };
        return [saving.id, next];
      }),
    );
  }, [announce, savings]);
}

function quartersOf(saving: Saving): number | null {
  if (saving.state !== "running" || saving.wholeMs === 0) return null;
  return Math.floor((4 * saving.doneMs) / saving.wholeMs);
}

function newsOf(saving: Saving, last: Heard, now: number): string | null {
  const { title } = saving;
  const { announce } = words.saving;
  if (saving.state === "running") {
    const quarters = quartersOf(saving) ?? 0;
    if (quarters <= last.quarters || quarters > 3 || now - last.toldAt < QUIET_MS) return null;
    return announce.part(title, quarters, saving.leftMs);
  }
  if (saving.state === last.state) return null;
  switch (saving.state) {
    case "finished":
      return announce.saved(title);
    case "stopped":
      return announce.stopped(title);
    case "failed":
      return announce.failed(title, words.saving.problem(saving.problem.kind, title));
    default:
      return null;
  }
}
