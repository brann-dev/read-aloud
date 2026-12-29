import { Link } from "@tanstack/react-router";
import { useEffect, useRef } from "react";

import { nothingHasFocus } from "../ui/focus";
import { words } from "../words";
import styles from "./EndMatter.module.css";

/** Under the last line, once it has been heard. */
export function EndMatter({ onListenAgain }: { onListenAgain: () => void }) {
  const again = useRef<HTMLButtonElement>(null);
  const section = useRef<HTMLElement>(null);

  useEffect(() => {
    section.current?.scrollIntoView({ block: "nearest" });
    // The play button has just gone. Somebody on the keyboard goes on from here.
    if (nothingHasFocus()) again.current?.focus({ preventScroll: true });
  }, []);

  return (
    <section ref={section} className={styles.end}>
      <h2>{words.player.theEnd}</h2>
      <div>
        <button ref={again} className="quiet-button" type="button" onClick={onListenAgain}>
          {words.player.listenAgain}
        </button>
        <Link className="press" to="/paste">
          {words.player.newText}
        </Link>
      </div>
    </section>
  );
}
