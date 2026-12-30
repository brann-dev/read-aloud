import { useEffect, useRef } from "react";

import type { Entry } from "../backend/types";
import { useAnnounce } from "../ui/announcer";
import { words } from "../words";

/** Says that something could not be read in, when that turns out: not at every start again. */
export function useFailureNews(entries: readonly Entry[]): void {
  const announce = useAnnounce();
  const reading = useRef<ReadonlySet<number>>(new Set());

  useEffect(() => {
    const said = entries.flatMap((entry) =>
      entry.state === "failed" && reading.current.has(entry.id)
        ? [words.library.announce.failed(entry.title, words.problem(entry.problem.kind, null))]
        : [],
    );
    reading.current = new Set(entries.filter((one) => one.state === "reading").map(({ id }) => id));
    if (said.length > 0) announce(said.join(" "));
  }, [announce, entries]);
}
