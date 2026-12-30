import type { Entry } from "../backend/types";
import { PageHead } from "../desk/PageHead";
import { EntryProblem } from "../library/EntryProblem";
import { Title } from "../ui/Title";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./TextPage.module.css";

/** It could not be read in. The page says so where the text would be, as the library does. */
export function NotRead({ entry }: { entry: Extract<Entry, { state: "failed" }> }) {
  useWindowTitle(words.windowTitle(entry.title));
  return (
    <main className={styles.page} aria-label={entry.title}>
      <PageHead />
      <div className={styles.scroll}>
        <div className={styles.column}>
          <h1 className={styles.title}>
            <Title>{entry.title}</Title>
          </h1>
          <p className={styles.source}>{words.library.from(entry)}</p>
          <EntryProblem entry={entry} />
        </div>
      </div>
    </main>
  );
}
