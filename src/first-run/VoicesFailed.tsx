import { useStartSetup } from "../backend/actions";
import type { Setup } from "../backend/types";
import { AlertIcon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./FirstRun.module.css";

/** The voices did not come, and there is nothing else in the app yet. */
export function VoicesFailed({ setup }: { setup: Extract<Setup, { state: "failed" }> }) {
  const startSetup = useStartSetup();
  useWindowTitle(words.appName);
  const { problem, totalBytes } = setup;
  // What happened is large, and what to do about it under that. Each is a sentence.
  const said = words.problem(problem.kind, totalBytes);
  const end = said.indexOf(". ") + 1;
  const [happened, advice] = end > 0 ? [said.slice(0, end), said.slice(end + 1)] : [said, ""];
  return (
    <main className={styles.page}>
      <div className={styles.inner}>
        <div className={styles.failed} role="alert">
          <AlertIcon />
          <h1>{happened}</h1>
          <div className={styles.promise}>
            <ProblemText problem={problem} says={advice} />
          </div>
        </div>
        <button className={`main-button ${styles.go}`} type="button" autoFocus onClick={startSetup}>
          {words.tryAgain}
        </button>
      </div>
    </main>
  );
}
