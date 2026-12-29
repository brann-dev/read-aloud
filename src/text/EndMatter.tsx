import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useRef } from "react";

import { useBackend } from "../backend/context";
import { libraryQuery } from "../backend/live";
import { useSpeed } from "../backend/speed";
import type { Place } from "../backend/types";
import { nextToHear } from "../library/order";
import { Icon } from "../ui/Icon";
import { words } from "../words";
import styles from "./EndMatter.module.css";

type Props = { id: number; onListen: (id: number, place?: Place) => void };

/** Under the last line, once it has been heard. */
export function EndMatter({ id, onListen }: Props) {
  const { data: library } = useSuspenseQuery(libraryQuery(useBackend()));
  const speed = useSpeed();
  const next = nextToHear(library.entries, id);
  const section = useRef<HTMLElement>(null);

  // The focus stays where it is: on the play button, as a rule, which now starts again.
  useEffect(() => {
    section.current?.scrollIntoView({ block: "nearest" });
  }, []);

  return (
    <section ref={section} className={styles.end}>
      <h2 className={styles.words}>{words.text.theEnd}</h2>
      <div className={styles.actions}>
        <button
          className="button"
          type="button"
          onClick={() => onListen(id, { chapter: 0, sentence: 0 })}
        >
          <Icon name="again" />
          {words.text.listenAgain}
        </button>
        <Link className={`button ${styles.toLibrary}`} to="/library">
          {words.text.backToLibrary}
        </Link>
      </div>
      {next !== null && (
        <section className={styles.next} aria-label={words.text.next}>
          <p className="small">{words.text.next}</p>
          <h3>{next.title}</h3>
          <p className="small">
            {words.library.fromAndLength(
              words.library.from(next),
              words.player.length(next.estimatedMs / speed),
            )}
          </p>
          <Link
            className="main-button"
            to="/read/$id"
            params={{ id: next.id }}
            onClick={() => onListen(next.id)}
          >
            <Icon name="play" />
            {words.text.listen}
          </Link>
        </section>
      )}
    </section>
  );
}
