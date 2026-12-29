import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { useBackend } from "../backend/context";
import { documentQuery } from "../backend/documents";
import type { Heard } from "../backend/heard";
import { playbackQuery, readingQuery, setupQuery } from "../backend/live";
import { useSpeed } from "../backend/speed";
import type { Document, Reading } from "../backend/types";
import { controlFor } from "./control";
import type { Control } from "./control";
import { timeline } from "./timeline";
import type { Timeline } from "./timeline";

/** The document that is being read, or would be on Play, whatever is being looked at. */
export type NowReading = {
  reading: Reading;
  heard: Heard;
  control: Control;
  /** The chapter the voice is in, once its text is here, and that chapter in time. */
  chapter: { document: Document; line: Timeline } | null;
};

const NOTHING_SPOKEN: Heard["durations"] = new Map();

/** Null while nothing has been opened. */
export function useNowReading(): NowReading | null {
  const backend = useBackend();
  const { data: setup } = useSuspenseQuery(setupQuery(backend));
  const { data: reading } = useSuspenseQuery(readingQuery(backend));
  const { data: heard } = useSuspenseQuery(playbackQuery(backend));
  const { data: document } = useQuery({
    ...documentQuery(backend, reading?.id ?? 0, reading?.chapter ?? 0),
    enabled: reading !== null,
  });

  const speed = useSpeed();
  const measured = document?.chapter === heard.chapter ? heard.durations : NOTHING_SPOKEN;
  const chapter = useMemo(
    () => (document === undefined ? null : { document, line: timeline(document, measured, speed) }),
    [document, measured, speed],
  );
  if (reading === null) return null;
  return { reading, heard, control: controlFor(setup, heard), chapter };
}
