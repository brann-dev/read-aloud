import { fetchedShare, stillFetching } from "../backend/fetched";
import type { Setup } from "../backend/types";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./SetupLine.module.css";

type Props = { setup: Setup; onRetry: () => void };

/** The foot of the page while the voices are on their way. Nothing once they are here. */
export function SetupLine({ setup, onRetry }: Props) {
  if (setup.state === "failed") {
    return (
      <footer className={styles.line}>
        <ProblemText problem={setup.problem} totalBytes={setup.totalBytes} />
        <button className="quiet-button" type="button" onClick={onRetry}>
          {words.tryAgain}
        </button>
      </footer>
    );
  }
  if (setup.state !== "downloading" || !stillFetching(setup)) return null;
  return (
    <footer className={styles.line}>
      {/* The words next to it say the same. */}
      <div className={styles.track} aria-hidden="true">
        <div style={{ width: `${100 * fetchedShare(setup)}%` }} />
      </div>
      <p className={styles.progress}>{words.setup.progress(setup.doneBytes, setup.totalBytes)}</p>
    </footer>
  );
}
