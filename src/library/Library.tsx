import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useRef } from "react";
import type { Ref } from "react";

import { useAddSheet } from "../add/AddProvider";
import { useBackend } from "../backend/context";
import { libraryQuery } from "../backend/live";
import type { NowReading } from "../player/useNowReading";
import { Savings } from "../saving/Savings";
import { nothingHasFocus } from "../ui/focus";
import { AlertIcon, Icon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { Wordmark } from "../ui/Wordmark";
import { UpdateLine } from "../updates/UpdateLine";
import { words } from "../words";
import styles from "./Library.module.css";
import { inOrder } from "./order";
import { Row } from "./Row";
import { useFailureNews } from "./useFailureNews";

type Props = {
  now: NowReading | null;
  /** The entry that is on the page. */
  shown: number | null;
  /** The page itself asks for the first thing to add, or has nothing to do with it yet. */
  asking: boolean;
  /** Before the first step of the first run there is nothing to set. */
  settings: boolean;
  ref: Ref<HTMLElement>;
};

/** The column on the left: everything that was added, and the way to add more. */
export function Library({ now, shown, asking, settings, ref }: Props) {
  const backend = useBackend();
  const { data: library } = useSuspenseQuery(libraryQuery(backend));
  const { saver } = backend;
  const atComputer = backend.phones !== null;
  const sheet = useAddSheet();
  useFailureNews(library.entries);
  const { entries, problem } = library;
  const empty = entries.length === 0;

  // An entry that is removed takes the focus with it. This is the nearest thing that stays.
  const add = useRef<HTMLButtonElement>(null);
  const listed = useRef(entries.length);
  useEffect(() => {
    if (entries.length < listed.current && nothingHasFocus()) add.current?.focus();
    listed.current = entries.length;
  }, [entries.length]);

  return (
    <nav ref={ref} className={styles.library} aria-label={words.library.name}>
      <header className={styles.head}>
        <Wordmark />
        {!(empty && asking) && (
          <>
            <button
              ref={add}
              className={`button ${styles.add}`}
              type="button"
              onClick={() => sheet.open()}
            >
              <Icon name="plus" />
              {words.add.add}
            </button>
            {atComputer && <p className={styles.hint}>{words.library.dropHint}</p>}
          </>
        )}
      </header>
      {problem !== null && (
        <div className={styles.problem}>
          <AlertIcon />
          <ProblemText problem={problem} says={words.library.problem(problem.kind)} />
        </div>
      )}
      <div className={styles.scroll}>
        {empty ? (
          <div className={styles.blank}>
            <p>{words.library.empty}</p>
            <i />
            <i />
            <i />
            <i />
          </div>
        ) : (
          <ul className={styles.rows} role="list">
            {inOrder(entries).map((entry) => (
              <Row
                key={entry.id}
                entry={entry}
                now={now?.reading.id === entry.id ? now : null}
                shown={entry.id === shown}
              />
            ))}
          </ul>
        )}
      </div>
      {saver !== null && <Savings saver={saver} />}
      {settings && backend.updates !== null && <UpdateLine updater={backend.updates} />}
      {settings && atComputer && (
        <Link className={styles.foot} to="/phones">
          {words.phones.title}
        </Link>
      )}
      {settings && (
        <Link className={styles.foot} to="/settings">
          {words.settings.title}
        </Link>
      )}
    </nav>
  );
}
