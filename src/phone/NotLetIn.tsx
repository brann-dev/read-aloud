import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import type { Refusal } from "./pairing";
import styles from "./NotLetIn.module.css";

/** All that a phone sees while the computer does not let it in, and what to do about it. */
export function NotLetIn({ why, onRetry }: { why: Refusal; onRetry: () => void }) {
  const { title, next } = words.phone.notLetIn[why];
  useWindowTitle(words.appName);
  return (
    <main className={styles.page}>
      <p className={styles.kicker}>{words.appName}</p>
      <div role="alert">
        <h1>{title}</h1>
        <p>{next}</p>
      </div>
      {why === "gone" && (
        <button className="main-button big" type="button" onClick={onRetry}>
          {words.tryAgain}
        </button>
      )}
    </main>
  );
}

/** The moment before the computer has answered. */
export function Connecting() {
  return (
    <main className={styles.page}>
      <p className={styles.kicker}>{words.appName}</p>
      <p role="status">{words.phone.connecting}</p>
    </main>
  );
}
