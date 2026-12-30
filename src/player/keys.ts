export type KeyAction =
  | "toggle"
  | "back"
  | "forward"
  | "back-paragraph"
  | "forward-paragraph"
  | "faster"
  | "slower"
  | "larger"
  | "smaller"
  | "leave";

/** What has the focus, as far as the keys care. */
export type Focus = "question" | "field" | "choice" | "button" | "page";

export type KeyPress = {
  key: string;
  shift: boolean;
  /** Ctrl, or Cmd on a Mac. */
  command: boolean;
  alt: boolean;
  /** The key is being held down and this is not its first press. */
  repeat: boolean;
};

export function focusOf(target: EventTarget | null): Focus {
  // Wherever the focus is: a press beside the buttons of the question takes it out of them.
  if (document.querySelector("dialog[open]") !== null) return "question";
  if (!(target instanceof Element)) return "page";
  if (target.closest("input[type=radio]") !== null) return "choice";
  if (target.closest("input, textarea, select, [contenteditable]") !== null) return "field";
  if (target.closest("button, summary") !== null) return "button";
  return "page";
}

/**
 * What a key does, or null when it is not ours to take: a button answers Space itself, a list
 * of choices answers the arrows, a question that has to be answered first answers everything,
 * and Alt belongs to the window.
 */
export function keyAction(press: KeyPress, focus: Focus): KeyAction | null {
  if (press.alt || focus === "field" || focus === "question") return null;
  if (press.command) return sizeAction(press.key);
  if (press.repeat) return null;
  switch (press.key) {
    case " ":
      return focus === "page" ? "toggle" : null;
    case "ArrowLeft":
      if (focus === "choice") return null;
      return press.shift ? "back-paragraph" : "back";
    case "ArrowRight":
      if (focus === "choice") return null;
      return press.shift ? "forward-paragraph" : "forward";
    case "ArrowUp":
      return focus === "choice" ? null : "faster";
    case "ArrowDown":
      return focus === "choice" ? null : "slower";
    case "Escape":
      return "leave";
    default:
      return null;
  }
}

function sizeAction(key: string): KeyAction | null {
  // On many keyboards + is Shift and =, and people press it without the Shift.
  if (key === "+" || key === "=") return "larger";
  if (key === "-" || key === "_") return "smaller";
  return null;
}
