import { useCallback, useState } from "react";
import type { CSSProperties, PointerEvent } from "react";

import type { Heard } from "../backend/heard";
import styles from "./Strip.module.css";
import { elapsedAt } from "./timeline";
import type { Timeline } from "./timeline";
import { usePosition } from "./usePosition";

/** With more chapters than this the marks are made smaller. */
const MANY = 20;

type Props = {
  line: Timeline | null;
  heard: Heard;
  /** Null while there is no voice to go anywhere. */
  onSeek: ((ms: number) => void) | null;
};

/**
 * How far along the whole document the voice is, with a mark where each chapter starts.
 * Pressing it, or dragging the knob, reads from there.
 *
 * For the eye and the hand only: as a slider it would call out every change over the voice.
 * The times under Play say the same in words, and the keys, the chapters and the sentences
 * lead to every place.
 */
export function Strip({ line, heard, onSeek }: Props) {
  /** Where the knob is while it is being dragged, from 0 to 1. */
  const [held, setHeld] = useState<number | null>(null);
  const share = held ?? <Share line={line} heard={heard} />;

  function grab(event: PointerEvent<HTMLElement>): void {
    if (onSeek === null || event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    setHeld(shareAt(event));
  }

  function letGo(event: PointerEvent<HTMLElement>): void {
    if (held === null) return;
    setHeld(null);
    if (line !== null) onSeek?.(shareAt(event) * line.totalMs);
  }

  return (
    <div
      className={styles.strip}
      data-many={(line?.marks.length ?? 0) > MANY}
      data-idle={onSeek === null}
      aria-hidden="true"
      onPointerDown={grab}
      onPointerMove={(event) => held !== null && setHeld(shareAt(event))}
      onPointerUp={letGo}
      onPointerCancel={() => setHeld(null)}
    >
      {line?.marks.map((ms, index) => (
        <i key={index} style={{ left: `${(100 * ms) / line.totalMs}%` }} />
      ))}
      {typeof share === "number" ? <Line share={share} /> : share}
    </div>
  );
}

function Share({ line, heard }: { line: Timeline | null; heard: Heard }) {
  const { playback } = heard;
  const thousandths = usePosition(
    heard,
    useCallback(
      (positionMs: number) =>
        line === null || line.totalMs === 0
          ? 0
          : Math.round((1000 * elapsedAt(line, playback, positionMs)) / line.totalMs),
      [line, playback],
    ),
  );
  return <Line share={thousandths / 1000} />;
}

function Line({ share }: { share: number }) {
  const at: CSSProperties & { "--at": string } = { "--at": `${share * 100}%` };
  return (
    <span className={styles.line} style={at}>
      <span className={styles.gone} />
      <span className={styles.knob} />
    </span>
  );
}

function shareAt({ currentTarget, clientX }: PointerEvent<HTMLElement>): number {
  const { left, width } = currentTarget.getBoundingClientRect();
  return width === 0 ? 0 : Math.min(1, Math.max(0, (clientX - left) / width));
}
