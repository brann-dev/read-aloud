import { useRef } from "react";

import { useBackend } from "../backend/context";
import { words } from "../words";
import { useAddSheet } from "./AddProvider";
import styles from "./ChooseFile.module.css";

/** What the system's own window offers. Anything can still be dropped, and is answered. */
const ACCEPT = ".pdf,.epub,.docx,.md,.markdown,.txt,.text";

/** The place to drop a file on, and the button for those who would rather look for it. */
export function ChooseFile({ autoFocus = false }: { autoFocus?: boolean }) {
  const { add } = useAddSheet();
  const input = useRef<HTMLInputElement>(null);
  const atComputer = useBackend().phones !== null;
  return (
    <div className={styles.zone}>
      {atComputer && <p className={styles.words}>{words.add.dropHere}</p>}
      <button
        className="main-button big"
        type="button"
        autoFocus={autoFocus}
        onClick={() => input.current?.click()}
      >
        {words.add.file}
      </button>
      <p className="small">{words.add.kinds}</p>
      <input
        ref={input}
        type="file"
        hidden
        multiple
        accept={ACCEPT}
        aria-label={words.add.file}
        onChange={({ currentTarget }) => {
          const files = [...(currentTarget.files ?? [])];
          // Or the same file could not be chosen a second time.
          currentTarget.value = "";
          if (files.length > 0) add({ way: "file", files });
        }}
      />
    </div>
  );
}
