import { useEffect, useId, useRef, useState } from "react";
import type { FocusEvent, ReactNode } from "react";

import { words } from "../words";
import styles from "./Setting.module.css";

type Props = {
  label: string;
  /** What is chosen now, or null while that is not known. */
  value: string | null;
  children: ReactNode;
};

/** A button that opens a slip of paper with a choice on it. The page stays usable behind it. */
export function Setting({ label, value, children }: Props) {
  const [open, setOpen] = useState(false);
  const holder = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const slip = useRef<HTMLElement>(null);
  const titleId = useId();

  useEffect(() => {
    if (!open) return undefined;
    const chosen = slip.current?.querySelector<HTMLElement>("input:checked");
    (chosen ?? slip.current)?.focus();

    const pressElsewhere = ({ target }: PointerEvent): void => {
      if (target instanceof Node && !holder.current?.contains(target)) setOpen(false);
    };
    const pressEscape = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      // Escape also leaves the player, but not while there is something to close.
      event.preventDefault();
      close();
    };
    document.addEventListener("pointerdown", pressElsewhere);
    document.addEventListener("keydown", pressEscape);
    return () => {
      document.removeEventListener("pointerdown", pressElsewhere);
      document.removeEventListener("keydown", pressEscape);
    };
  }, [open]);

  function close(): void {
    setOpen(false);
    button.current?.focus();
  }

  function leave({ currentTarget, relatedTarget }: FocusEvent): void {
    // Null is a press on something that takes no focus, such as a label in the slip.
    if (relatedTarget !== null && !currentTarget.contains(relatedTarget)) setOpen(false);
  }

  return (
    <div ref={holder} className={styles.setting} onBlur={leave}>
      <button
        ref={button}
        className={styles.button}
        type="button"
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <span className={styles.label}>{label}</span>
        {value !== null && <span className={styles.value}> {value}</span>}
      </button>
      {open && (
        <section
          ref={slip}
          className={styles.slip}
          role="dialog"
          aria-labelledby={titleId}
          tabIndex={-1}
        >
          <div className={styles.head}>
            <h2 id={titleId}>{label}</h2>
            <button className="quiet-button" type="button" onClick={close}>
              {words.close}
            </button>
          </div>
          {children}
        </section>
      )}
    </div>
  );
}
