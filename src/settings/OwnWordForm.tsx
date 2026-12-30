import { useMutation } from "@tanstack/react-query";
import { useEffect, useId, useRef, useState } from "react";
import type { FormEvent, KeyboardEvent } from "react";

import { toProblem } from "../backend/problem";
import type { OwnWord, OwnWords } from "../backend/types";
import { AlertIcon, Icon } from "../ui/Icon";
import { PlayingMark } from "../ui/PlayingMark";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import type { Hearing } from "./OwnWordsPart";
import styles from "./OwnWords.module.css";

/** As long as the backend takes them. */
const LONGEST = 60;

type Props = {
  /** The word that is changed, or null for a new one. */
  own: OwnWord | null;
  ownWords: OwnWords;
  hearing: Hearing;
  onSaved: (own: OwnWord) => void;
  onCancel: () => void;
};

export function OwnWordForm({ own, ownWords, hearing, onSaved, onCancel }: Props) {
  const [word, setWord] = useState(own?.word ?? "");
  const [said, setSaid] = useState(own?.said ?? "");
  const wordField = useRef<HTMLInputElement>(null);
  const saidField = useRef<HTMLInputElement>(null);
  const wordNote = useId();
  const saidNote = useId();
  const typed = { word: word.trim(), said: said.trim() };
  const save = useMutation({
    mutationFn: () => ownWords.set(typed, own?.word),
    onSuccess: () => onSaved(typed),
    onError: (error) => {
      const { kind } = toProblem(error);
      if (kind === "no-word") wordField.current?.focus();
      if (kind === "no-spelling") saidField.current?.focus();
    },
  });

  useEffect(() => {
    wordField.current?.focus();
    wordField.current?.select();
  }, []);

  function forgetErrors(): void {
    save.reset();
    hearing.forgetError();
  }

  function submit(event: FormEvent): void {
    event.preventDefault();
    if (!save.isPending) save.mutate();
  }

  function leave(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    event.preventDefault();
    onCancel();
  }

  const error = save.error ?? hearing.error;
  const problem = error === null ? null : toProblem(error);
  const isOf = (kind: "no-word" | "no-spelling") => problem?.kind === kind;
  const isElsewhere = problem !== null && !isOf("no-word") && !isOf("no-spelling");
  const sounds = hearing.sounding !== null && hearing.sounding === typed.said;
  const hasCapital = /\p{Lu}/u.test(word);
  return (
    <form className={styles.form} onSubmit={submit} onKeyDown={leave}>
      <div>
        <label className="field">
          {words.ownWords.word}
          <input
            ref={wordField}
            type="text"
            value={word}
            maxLength={LONGEST}
            spellCheck={false}
            autoComplete="off"
            aria-invalid={isOf("no-word")}
            aria-describedby={wordNote}
            onChange={(event) => {
              setWord(event.target.value);
              forgetErrors();
            }}
          />
        </label>
        <div id={wordNote} className={styles.note}>
          {isOf("no-word") && <Wrong says={words.problem("no-word", null)} />}
          {hasCapital && <p>{words.ownWords.capital}</p>}
        </div>
      </div>
      <div>
        <label className="field">
          {words.ownWords.said}
          <input
            ref={saidField}
            type="text"
            value={said}
            maxLength={LONGEST}
            spellCheck={false}
            autoCapitalize="off"
            autoComplete="off"
            aria-invalid={isOf("no-spelling")}
            aria-describedby={saidNote}
            onChange={(event) => {
              setSaid(event.target.value);
              forgetErrors();
            }}
          />
        </label>
        <div id={saidNote} className={styles.note}>
          {isOf("no-spelling") && <Wrong says={words.problem("no-spelling", null)} />}
          <p>{words.ownWords.how}</p>
        </div>
      </div>
      {isElsewhere && <ProblemText problem={problem} />}
      <div className={styles.actions}>
        <button
          className="button"
          type="button"
          aria-disabled={!hearing.able}
          onClick={() => hearing.press(typed.said)}
        >
          {sounds ? <PlayingMark /> : <Icon name="play" />}
          {sounds ? words.ownWords.stop : words.ownWords.hear}
        </button>
        <button className="button" type="button" onClick={onCancel}>
          {words.cancel}
        </button>
        <button className="main-button" type="submit">
          {words.ownWords.save}
        </button>
      </div>
    </form>
  );
}

function Wrong({ says }: { says: string }) {
  return (
    <p className={styles.wrong} role="alert">
      <AlertIcon />
      {says}
    </p>
  );
}
