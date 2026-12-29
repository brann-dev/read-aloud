import { useEffect, useRef, useState } from "react";
import type { FormEvent, KeyboardEvent } from "react";

import { useEntryActions } from "../backend/actions";
import { toProblem } from "../backend/problem";
import type { Entry } from "../backend/types";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./Row.module.css";

type Props = { entry: Entry; onDone: () => void };

export function RenameForm({ entry, onDone }: Props) {
  const { rename } = useEntryActions();
  const [title, setTitle] = useState(entry.title);
  const field = useRef<HTMLInputElement>(null);

  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, []);

  function save(event: FormEvent): void {
    event.preventDefault();
    // An emptied field is not a title: the one it had stays.
    if (title.trim() === "" || title.trim() === entry.title) return onDone();
    rename.mutate({ id: entry.id, title: title.trim() }, { onSuccess: onDone });
  }

  function leave(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    event.preventDefault();
    onDone();
  }

  return (
    <form className={styles.rename} onSubmit={save} onKeyDown={leave}>
      <label className="field">
        {words.library.newTitle}
        <input
          ref={field}
          type="text"
          value={title}
          onChange={(event) => setTitle(event.target.value)}
        />
      </label>
      {rename.error !== null && <ProblemText problem={toProblem(rename.error)} />}
      <div className={styles.actions}>
        <button className="main-button little" type="submit">
          {words.library.save}
        </button>
        <button className="button little" type="button" onClick={onDone}>
          {words.cancel}
        </button>
      </div>
    </form>
  );
}
