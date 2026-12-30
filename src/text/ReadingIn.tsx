import type { Entry } from "../backend/types";
import { PageHead } from "../desk/PageHead";
import { textSize } from "../settings/textSize";
import { Title } from "../ui/Title";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./TextPage.module.css";

/** Lines where the text will be, as wide as lines of text are, in percent. */
const PARAGRAPHS = [
  [100, 97, 99, 62],
  [98, 100, 95, 99, 38],
];

/** Just added, and its text is not here yet. It turns into the text by itself. */
export function ReadingIn({ entry }: { entry: Entry }) {
  useWindowTitle(words.windowTitle(entry.title));
  return (
    <main className={styles.page} aria-label={entry.title}>
      <PageHead />
      <div className={styles.scroll}>
        <div className={styles.column} data-size={textSize.use()}>
          <h1 className={styles.title}>
            <Title>{entry.title}</Title>
          </h1>
          <p className={styles.source}>{words.library.from(entry)}</p>
          <p className={styles.waiting}>
            <b>{words.library.readingIn}</b> {words.text.readingIn}
          </p>
          <div className={styles.ghost} aria-hidden="true">
            {PARAGRAPHS.map((lines, paragraph) => (
              <p key={paragraph}>
                {lines.map((width, line) => (
                  <i key={line} style={{ width: `${width}%` }} />
                ))}
              </p>
            ))}
          </div>
        </div>
      </div>
    </main>
  );
}
