import { useCallback, useMemo } from "react";

import type { Heard } from "../backend/heard";
import type { Sentence } from "../backend/types";
import { words } from "../words";
import styles from "./Progress.module.css";
import { elapsedAt, timeline } from "./timeline";
import type { Timeline } from "./timeline";
import { usePosition } from "./usePosition";

type Props = { sentences: readonly Sentence[]; heard: Heard };

/** How far along the whole document the voice is. The times under it say it in words. */
export function Track({ sentences, heard }: Props) {
  const line = useTimeline(sentences, heard);
  const { playback } = heard;
  const thousandths = usePosition(
    heard,
    useCallback(
      (positionMs: number) =>
        line.totalMs === 0
          ? 0
          : Math.round((1000 * elapsedAt(line, playback, positionMs)) / line.totalMs),
      [line, playback],
    ),
  );
  return (
    <div className={styles.track} aria-hidden="true">
      <div style={{ width: `${thousandths / 10}%` }} />
    </div>
  );
}

export function Times({ sentences, heard }: Props) {
  const line = useTimeline(sentences, heard);
  const { playback } = heard;
  const seconds = usePosition(
    heard,
    useCallback(
      (positionMs: number) => Math.floor(elapsedAt(line, playback, positionMs) / 1000),
      [line, playback],
    ),
  );
  // At the end there is nothing left, and what was heard is the whole of it: rounded up as
  // the length under the title is, where the running time is rounded down.
  if (playback.state === "finished") {
    return (
      <p className={styles.times}>
        <span>{words.player.timeSoFar(Math.ceil(line.totalMs / 1000) * 1000)}</span>
      </p>
    );
  }
  return (
    <p className={styles.times}>
      <span>{words.player.timeSoFar(seconds * 1000)}</span>
      <span className={styles.between}> · </span>
      <span className={styles.left}>{words.player.timeLeft(line.totalMs - seconds * 1000)}</span>
    </p>
  );
}

function useTimeline(sentences: readonly Sentence[], { durations }: Heard): Timeline {
  return useMemo(() => timeline(sentences, durations), [sentences, durations]);
}
