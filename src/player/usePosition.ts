import { useEffect, useState } from "react";

import { positionAt } from "../backend/heard";
import type { Heard } from "../backend/heard";

/**
 * Something that depends on how far into its sentence the voice is. The backend says so only
 * when a sentence starts, pauses or carries on; in between this goes by the clock, a frame
 * at a time and only while the voice speaks.
 *
 * `read` must be the same function from one render to the next, and must give a number that
 * changes no more often than the screen has to: the component is drawn again when it does.
 */
export function usePosition<Value extends number | null>(
  heard: Heard,
  read: (positionMs: number) => Value,
): Value {
  const [value, setValue] = useState(() => read(positionAt(heard, performance.now())));

  useEffect(() => {
    const update = (): void => setValue(read(positionAt(heard, performance.now())));
    update();
    if (heard.playback.state !== "playing") return undefined;
    let frame = requestAnimationFrame(function tick() {
      update();
      frame = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(frame);
  }, [heard, read]);

  return value;
}
