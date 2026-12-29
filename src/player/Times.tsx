import { useCallback } from "react";

import type { Heard } from "../backend/heard";
import { words } from "../words";
import { elapsedAt } from "./timeline";
import type { Timeline } from "./timeline";
import { usePosition } from "./usePosition";

type Props = { line: Timeline; heard: Heard };

/** Time gone and time left in the whole document. */
export function Times({ line, heard }: Props) {
  const seconds = useSecondsHeard({ line, heard });
  // At the end there is nothing left, and what was heard is the whole of it: rounded up as
  // the length under the title is, where the running time is rounded down.
  if (heard.playback.state === "finished") {
    const whole = Math.ceil(line.totalMs / 1000) * 1000;
    return `${words.player.timeSoFar(whole)} · ${words.player.timeDone}`;
  }
  const left = words.player.timeLeft(line.totalMs - seconds * 1000);
  return `${words.player.timeSoFar(seconds * 1000)} · ${left}`;
}

/** The same time left, for the library, so that the two never differ by a second. */
export function TimeLeft({ line, heard, playing }: Props & { playing: boolean }) {
  const seconds = useSecondsHeard({ line, heard });
  const left = words.player.timeLeft(line.totalMs - seconds * 1000);
  return playing ? words.library.playing(left) : left;
}

function useSecondsHeard({ line, heard }: Props): number {
  const { playback } = heard;
  return usePosition(
    heard,
    useCallback(
      (positionMs: number) => Math.floor(elapsedAt(line, playback, positionMs) / 1000),
      [line, playback],
    ),
  );
}
