import { useEffect, useEffectEvent } from "react";

import { focusOf, keyAction } from "./keys";
import type { KeyAction } from "./keys";

/** Hears the player's keys, wherever in the window the focus is. */
export function usePlayerKeys(act: (action: KeyAction) => void): void {
  const press = useEffectEvent((event: KeyboardEvent) => {
    // Taken already, by the text or by an open list.
    if (event.defaultPrevented) return;
    const { key, shiftKey: shift, altKey: alt, repeat } = event;
    const command = event.ctrlKey || event.metaKey;
    const action = keyAction({ key, shift, command, alt, repeat }, focusOf(event.target));
    if (action === null) return;
    // Space would scroll the page, and Ctrl and + would zoom it.
    event.preventDefault();
    act(action);
  });

  useEffect(() => {
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, []);
}
