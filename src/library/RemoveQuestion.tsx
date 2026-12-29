import { useEffect, useId, useRef } from "react";

import { useEntryActions } from "../backend/actions";
import { toProblem } from "../backend/problem";
import type { Entry } from "../backend/types";
import { useAnnounce } from "../ui/announcer";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./RemoveQuestion.module.css";

type Props = { entry: Entry; onDone: () => void };

/** Nothing goes out of the library without this having been answered. */
export function RemoveQuestion({ entry, onDone }: Props) {
  const { remove } = useEntryActions();
  const announce = useAnnounce();
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const noteId = useId();

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  function removeIt(): void {
    // Its row, and this question with it, is gone by the time the answer comes. A refusal
    // is shown from `remove.error`.
    remove.mutateAsync(entry.id).then(
      () => announce(words.library.announce.removed(entry.title)),
      () => undefined,
    );
  }

  return (
    <dialog
      ref={dialog}
      className={styles.question}
      aria-labelledby={titleId}
      aria-describedby={noteId}
      // Escape closes it by itself, which is the same as keeping the entry.
      onClose={onDone}
    >
      <h2 id={titleId}>{words.library.removeQuestion(entry.title)}</h2>
      <p id={noteId}>{words.library.removeNote}</p>
      {remove.error !== null && <ProblemText problem={toProblem(remove.error)} />}
      <div className={styles.answers}>
        {/* First, so that it has the focus: a key pressed by accident keeps the entry. */}
        <button className="button" type="button" onClick={() => dialog.current?.close()}>
          {words.library.keep}
        </button>
        <button className="main-button" type="button" onClick={removeIt}>
          {words.library.remove}
        </button>
      </div>
    </dialog>
  );
}
