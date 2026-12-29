import { useEffect, useEffectEvent, useState } from "react";

/** Longer than the longest pause between two `dragover` events of a file held still. */
const GONE_AFTER_MS = 700;

function carriesFiles(event: DragEvent): boolean {
  return event.dataTransfer?.types.includes("Files") ?? false;
}

/**
 * Files dropped anywhere on the window. Gives whether some are being held over it.
 *
 * While `able` is false a drop does nothing. It is still taken: the window would otherwise
 * leave the app and show the file.
 */
export function useDropFiles(able: boolean, onDrop: (files: File[]) => void): boolean {
  const [held, setHeld] = useState(false);
  const dropped = useEffectEvent((event: DragEvent) => {
    const files = [...(event.dataTransfer?.files ?? [])];
    if (able && files.length > 0) onDrop(files);
  });

  useEffect(() => {
    let gone: ReturnType<typeof setTimeout> | undefined;
    const letGo = (): void => {
      clearTimeout(gone);
      setHeld(false);
    };
    const over = (event: DragEvent): void => {
      if (!carriesFiles(event)) return;
      event.preventDefault();
      if (event.dataTransfer !== null) event.dataTransfer.dropEffect = "copy";
      setHeld(true);
      // Leaving the window is not told alike everywhere. That the events stop is.
      clearTimeout(gone);
      gone = setTimeout(letGo, GONE_AFTER_MS);
    };
    const leave = ({ clientX: x, clientY: y }: DragEvent): void => {
      if (x <= 0 || y <= 0 || x >= window.innerWidth || y >= window.innerHeight) letGo();
    };
    const drop = (event: DragEvent): void => {
      if (!carriesFiles(event)) return;
      event.preventDefault();
      letGo();
      dropped(event);
    };
    window.addEventListener("dragenter", over);
    window.addEventListener("dragover", over);
    window.addEventListener("dragleave", leave);
    window.addEventListener("drop", drop);
    return () => {
      clearTimeout(gone);
      window.removeEventListener("dragenter", over);
      window.removeEventListener("dragover", over);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("drop", drop);
    };
  }, []);

  return able && held;
}
