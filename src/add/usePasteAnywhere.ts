import { useEffect, useEffectEvent } from "react";

import { whatIsPasted } from "./clipboard";
import type { Pasted } from "./clipboard";

/** Ctrl or Cmd and V where there is no field to paste into. */
export function usePasteAnywhere(able: boolean, onPaste: (pasted: Pasted) => void): void {
  const paste = useEffectEvent((event: ClipboardEvent) => {
    if (!able || event.defaultPrevented) return;
    const { target } = event;
    const taken = "input:not([type=radio]), textarea, [contenteditable], dialog";
    if (target instanceof Element && target.closest(taken) !== null) return;
    const pasted = whatIsPasted(event.clipboardData?.getData("text/plain") ?? "");
    if (pasted === null) return;
    event.preventDefault();
    onPaste(pasted);
  });

  useEffect(() => {
    window.addEventListener("paste", paste);
    return () => window.removeEventListener("paste", paste);
  }, []);
}
