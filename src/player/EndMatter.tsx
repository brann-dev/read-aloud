import { Link } from "@tanstack/react-router";
import { useEffect, useRef } from "react";

import { words } from "../words";
import styles from "./EndMatter.module.css";

/** Under the last line, once it has been heard. */
export function EndMatter({ onListenAgain }: { onListenAgain: () => void }) {
  const section = useRef<HTMLElement>(null);

  // The focus stays where it is: on the play button, as a rule, which now starts again.
  useEffect(() => {
    section.current?.scrollIntoView({ block: "nearest" });
  }, []);

  return (
    <section ref={section} className={styles.end}>
      <h2>{words.player.theEnd}</h2>
      <div>
        <button className="quiet-button" type="button" onClick={onListenAgain}>
          {words.player.listenAgain}
        </button>
        <Link className="press" to="/paste">
          {words.player.newText}
        </Link>
      </div>
    </section>
  );
}
