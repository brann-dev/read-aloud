import { useEffect, useId, useRef, useState } from "react";
import type { FocusEvent, ReactNode } from "react";

import { words } from "../words";
import { Icon } from "./Icon";
import styles from "./Pop.module.css";

type Props = {
  title: string;
  /** What is on the button that opens it. */
  button: ReactNode;
  /** The button's name, where what is on it does not say enough. */
  buttonName?: string;
  buttonClass: string | undefined;
  /** Where it opens, from the button: above it for the player, below it for the text. */
  opens: "above" | "below";
  children: ReactNode | ((close: () => void) => ReactNode);
};

/** A button that opens a choice beside it. The rest of the window stays usable meanwhile. */
export function Pop({ title, button, buttonName, buttonClass, opens, children }: Props) {
  const [open, setOpen] = useState(false);
  const holder = useRef<HTMLDivElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const pop = useRef<HTMLElement>(null);
  const titleId = useId();

  useEffect(() => {
    if (!open) return undefined;
    const chosen = pop.current?.querySelector<HTMLElement>("input:checked, [aria-current]");
    (chosen ?? pop.current)?.focus();
    chosen?.scrollIntoView({ block: "center" });

    const pressElsewhere = ({ target }: PointerEvent): void => {
      if (target instanceof Node && !holder.current?.contains(target)) setOpen(false);
    };
    const pressEscape = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      // Escape also leads back to the library, but not while there is something to close.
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
    opener.current?.focus();
  }

  function leave({ currentTarget, relatedTarget }: FocusEvent): void {
    // Null is a press on something that takes no focus, such as a label in the list.
    if (relatedTarget !== null && !currentTarget.contains(relatedTarget)) setOpen(false);
  }

  return (
    <div ref={holder} className={styles.holder} onBlur={leave}>
      <button
        ref={opener}
        className={buttonClass}
        type="button"
        aria-label={buttonName}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {button}
      </button>
      {open && (
        <section
          ref={pop}
          className={styles.pop}
          data-opens={opens}
          role="dialog"
          aria-labelledby={titleId}
          tabIndex={-1}
        >
          <header className={styles.head}>
            <h2 id={titleId}>{title}</h2>
            <button className={styles.close} type="button" aria-label={words.close} onClick={close}>
              <Icon name="close" />
            </button>
          </header>
          {typeof children === "function" ? children(close) : children}
        </section>
      )}
    </div>
  );
}
