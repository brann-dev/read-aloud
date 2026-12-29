import type { Problem } from "../backend/types";
import { words } from "../words";
import styles from "./ProblemText.module.css";

type Props = {
  problem: Problem;
  /** How much the voices need, when the problem is about fetching them. */
  totalBytes?: number;
  /** Other words for it, where what it means depends on where it happened. */
  says?: string;
};

/** What went wrong, in words; what the backend said about it only when nothing better is known. */
export function ProblemText({ problem, totalBytes, says }: Props) {
  return (
    <div className={styles.problem}>
      <p>{says ?? words.problem(problem.kind, totalBytes ?? null)}</p>
      <ProblemDetails problem={problem} />
    </div>
  );
}

function ProblemDetails({ problem }: { problem: Problem }) {
  if (problem.kind !== "other" || problem.detail === "") return null;
  return (
    <details>
      <summary>{words.details}</summary>
      <pre>{problem.detail}</pre>
    </details>
  );
}
