import { AlertIcon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { useAddSheet } from "./AddProvider";
import styles from "./AddSheet.module.css";

/** Why the last thing was not added, beside the way to try again. */
export function AddProblem() {
  const { refusal } = useAddSheet();
  if (refusal === null) return null;
  const { names, problem } = refusal;
  return (
    <div className={styles.problem} role="alert">
      <AlertIcon />
      <div>
        {names.some((name) => name !== "") && <p>{words.add.notAdded(names)}</p>}
        <ProblemText problem={problem} />
      </div>
    </div>
  );
}
