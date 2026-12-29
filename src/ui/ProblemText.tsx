import type { Problem } from "../backend/types";
import { words } from "../words";
import styles from "./ProblemText.module.css";

type Props = {
  problem: Problem;
  /** How much the voices need, when the problem is about fetching them. */
  totalBytes?: number;
};

/** What went wrong, in words; what the backend said about it only when nothing better is known. */
export function ProblemText({ problem, totalBytes }: Props) {
  return (
    <div className={styles.problem}>
      <p>{words.problem(problem.kind, totalBytes ?? null)}</p>
      {problem.kind === "other" && problem.detail !== "" && (
        <details>
          <summary>{words.details}</summary>
          <pre>{problem.detail}</pre>
        </details>
      )}
    </div>
  );
}
