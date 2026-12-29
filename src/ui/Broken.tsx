import { toProblem } from "../backend/problem";
import { words } from "../words";
import styles from "./Broken.module.css";
import { ProblemText } from "./ProblemText";
import { Wordmark } from "./Wordmark";

type Props = { error: unknown; onRetry: () => void };

/** The page for a fault nothing else has caught, such as a backend that does not answer. */
export function Broken({ error, onRetry }: Props) {
  // Whatever kind it claims to be, on this page only its detail is of use.
  const problem = { kind: "other", detail: toProblem(error).detail } as const;
  return (
    <main className={styles.page}>
      <h1>
        <Wordmark />
      </h1>
      <div role="alert">
        <ProblemText problem={problem} />
      </div>
      <button className="main-button big" type="button" onClick={onRetry}>
        {words.tryAgain}
      </button>
    </main>
  );
}
