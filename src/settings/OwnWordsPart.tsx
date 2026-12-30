import { useMutation, useSuspenseQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";

import { useBackend } from "../backend/context";
import { ownWordsQuery, setupQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { useSamples } from "../backend/samples";
import type { OwnWord, OwnWords } from "../backend/types";
import { useAnnounce } from "../ui/announcer";
import { Icon } from "../ui/Icon";
import { PlayingMark } from "../ui/PlayingMark";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { OwnWordForm } from "./OwnWordForm";
import styles from "./OwnWords.module.css";

/** Which form is open: that of a new word, or of the one that has this name. */
type Writing = { of: string | null } | null;

/** Words that are said wrong, and how the person wants them said. */
export function OwnWordsPart({ ownWords }: { ownWords: OwnWords }) {
  const { data: list } = useSuspenseQuery(ownWordsQuery(ownWords));
  const [writing, setWriting] = useState<Writing>(null);
  const announce = useAnnounce();
  const hearing = useHearing(ownWords);
  const forget = useMutation({
    mutationFn: ({ word }: OwnWord) => ownWords.forget(word),
    onSuccess: (_nothing, { word }) => announce(words.ownWords.removed(word)),
  });
  const part = useRef<HTMLDivElement>(null);
  /**
   * What gets the focus once the page has been drawn again: a word's button, or that for a new
   * one. And the word that was just kept: where the form went, the page has moved under it.
   */
  const next = useRef<{ to: string | null; kept: string | null } | null>(null);

  useEffect(() => {
    if (next.current === null) return;
    const { to, kept } = next.current;
    next.current = null;
    const buttons = [...(part.current?.querySelectorAll<HTMLElement>("[data-of]") ?? [])];
    const of = (word: string | null) => buttons.find((button) => button.dataset["of"] === word);
    (of(to) ?? buttons.at(-1))?.focus();
    of(kept)?.closest("li")?.scrollIntoView({ block: "nearest" });
  });

  function close(to: string | null, kept: string | null = null): void {
    next.current = { to, kept };
    setWriting(null);
  }

  function remove(own: OwnWord): void {
    const at = list.findIndex(({ word }) => word === own.word);
    // It stays on what comes in the place of this one.
    const after = list[at + 1] ?? list[at - 1];
    forget.mutate(own, { onSuccess: () => close(after?.word ?? null) });
  }

  const problem = forget.error ?? hearing.error;
  const form = (own: OwnWord | null) => (
    <OwnWordForm
      own={own}
      ownWords={ownWords}
      hearing={hearing}
      onSaved={(saved) => {
        announce(words.ownWords.kept(saved.word, saved.said));
        close(own === null ? null : saved.word, saved.word);
      }}
      onCancel={() => close(own?.word ?? null)}
    />
  );
  return (
    <div ref={part} className={styles.part}>
      <p className={styles.lede}>{words.ownWords.lede}</p>
      {writing === null && problem !== null && <ProblemText problem={toProblem(problem)} />}
      {list.length > 0 && (
        <ul className={styles.list} role="list" aria-label={words.ownWords.list}>
          {list.map((own) => (
            <li key={own.word}>
              {writing?.of === own.word ? (
                form(own)
              ) : (
                <div className={styles.row}>
                  <HearButton own={own} hearing={hearing} />
                  <span className={styles.word}>{own.word}</span>{" "}
                  <span className={styles.said}>{words.ownWords.quoted(own.said)}</span>
                  <div className={styles.both}>
                    <button
                      className="button little"
                      type="button"
                      data-of={own.word}
                      aria-label={words.ownWords.changeWord(own.word)}
                      onClick={() => setWriting({ of: own.word })}
                    >
                      {words.ownWords.change}
                    </button>
                    <button
                      className="button little"
                      type="button"
                      aria-label={words.ownWords.removeWord(own.word)}
                      onClick={() => remove(own)}
                    >
                      {words.ownWords.remove}
                    </button>
                  </div>
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
      {writing !== null && writing.of === null ? (
        form(null)
      ) : (
        <p>
          <button
            className="button"
            type="button"
            data-of=""
            onClick={() => setWriting({ of: null })}
          >
            <Icon name="plus" />
            {words.ownWords.add}
          </button>
        </p>
      )}
      {!hearing.able && (list.length > 0 || writing !== null) && (
        <p className={styles.lede}>{words.ownWords.notYet}</p>
      )}
    </div>
  );
}

function HearButton({ own: { word, said }, hearing }: { own: OwnWord; hearing: Hearing }) {
  const sounds = hearing.sounding === said;
  return (
    <button
      className={styles.hear}
      type="button"
      data-sounds={sounds}
      aria-disabled={!hearing.able}
      aria-label={sounds ? words.ownWords.stopWord(word) : words.ownWords.hearWord(word)}
      onClick={() => hearing.press(said)}
    >
      {sounds ? <PlayingMark /> : <Icon name="play" />}
    </button>
  );
}

export type Hearing = {
  /** The voices are there. */
  able: boolean;
  /** What sounds just now, by its spelling. */
  sounding: string | null;
  /** Says it, or stops it if it is what sounds. */
  press: (said: string) => void;
  /** Why the last one did not sound. */
  error: Error | null;
  forgetError: () => void;
};

/** One thing sounds at a time, and it may be a voice's sample from further up the page. */
function useHearing(ownWords: OwnWords): Hearing {
  const { data: setup } = useSuspenseQuery(setupQuery(useBackend()));
  const { sounding, stop } = useSamples();
  const { mutate, error, reset } = useMutation({ mutationFn: (said: string) => ownWords.hear(said) });
  const able = setup.state === "ready";
  return {
    able,
    sounding,
    press: (said) => {
      if (!able) return;
      if (said === sounding) stop();
      else mutate(said);
    },
    error,
    forgetError: reset,
  };
}
