import { useState } from "react";

import { useAddSheet } from "../add/AddProvider";
import { useEntryActions } from "../backend/actions";
import { toProblem } from "../backend/problem";
import { AlertIcon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./EntryProblem.module.css";
import { waysOn } from "./failure";
import type { FailedEntry } from "./failure";
import { RemoveQuestion } from "./RemoveQuestion";

/** Why something could not be read in, and what can be done about it. */
export function EntryProblem({ entry }: { entry: FailedEntry }) {
  const { retry } = useEntryActions();
  const sheet = useAddSheet();
  const [asking, setAsking] = useState(false);
  const ways = waysOn(entry);
  const problem = retry.error === null ? entry.problem : toProblem(retry.error);
  return (
    <>
      <div className={styles.message}>
        <AlertIcon />
        <ProblemText problem={problem} />
      </div>
      <div className={styles.actions}>
        {ways.includes("retry") && (
          <button className="button little" type="button" onClick={() => retry.mutate(entry.id)}>
            {words.tryAgain}
          </button>
        )}
        {ways.includes("paste") && (
          <button className="button little" type="button" onClick={() => sheet.open({ way: "text" })}>
            {words.add.text}
          </button>
        )}
        <button className="button little" type="button" onClick={() => setAsking(true)}>
          {words.library.remove}
        </button>
      </div>
      {asking && <RemoveQuestion entry={entry} onDone={() => setAsking(false)} />}
    </>
  );
}
