import { useMutation } from "@tanstack/react-query";
import { useEffect, useId, useRef } from "react";

import { toProblem } from "../backend/problem";
import type { Level, LevelId, QualityChooser } from "../backend/types";
import styles from "../library/RemoveQuestion.module.css";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";

type Props = {
  chooser: QualityChooser;
  level: Level;
  /** What reads on, when it is the one in use that goes. */
  readsOnIn: LevelId | null;
  onRemoved: () => void;
  onDone: () => void;
};

/** Hundreds of megabytes that would have to be downloaded again do not go without a question. */
export function RemoveQuality({ chooser, level, readsOnIn, onRemoved, onDone }: Props) {
  const { id, bytes } = level;
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const noteId = useId();
  const remove = useMutation({
    mutationFn: () => chooser.remove(id),
    onSuccess: () => {
      onRemoved();
      dialog.current?.close();
    },
  });

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  const refused = remove.error === null ? null : toProblem(remove.error);
  return (
    <dialog
      ref={dialog}
      className={styles.question}
      aria-labelledby={titleId}
      aria-describedby={noteId}
      // Escape closes it by itself, which is the same as keeping it.
      onClose={onDone}
    >
      <h2 id={titleId}>{words.quality.removeQuestion(id)}</h2>
      <p id={noteId}>
        {words.quality.removeNote(bytes)}
        {readsOnIn !== null && ` ${words.quality.readsOnIn(readsOnIn)}`}
      </p>
      {refused !== null && (
        <div role="alert">
          <ProblemText problem={refused} says={words.quality.problem(refused.kind, bytes)} />
        </div>
      )}
      <div className={styles.answers}>
        {/* First, so that it has the focus: a key pressed by accident keeps it. */}
        <button className="button" type="button" onClick={() => dialog.current?.close()}>
          {words.quality.keep}
        </button>
        <button
          className="main-button"
          type="button"
          aria-disabled={remove.isPending}
          onClick={() => !remove.isPending && remove.mutate()}
        >
          {words.quality.remove}
        </button>
      </div>
    </dialog>
  );
}
