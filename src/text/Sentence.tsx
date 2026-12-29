import { memo, useCallback, useEffect } from "react";

import type { Word } from "../backend/types";
import type { Heard } from "../backend/heard";
import { wordAt } from "../player/timeline";
import { usePosition } from "../player/usePosition";
import styles from "./ReadingText.module.css";

type Props = {
  index: number;
  text: string;
  /** The Tab key stops at one sentence only; the arrows go on from there. */
  tabStop: boolean;
  /** For the sentence being spoken, or the one that will be: where the voice is. */
  heard: Heard | null;
  onWord: () => void;
};

/** A sentence reads as text and works as a button. Its presses are taken by the whole text. */
export const Sentence = memo(function Sentence({ index, text, tabStop, heard, onWord }: Props) {
  const spoken = heard !== null && "words" in heard.playback ? heard.playback.words : null;
  return (
    <span
      role="button"
      tabIndex={tabStop ? 0 : -1}
      className={styles.sentence}
      data-sentence={index}
      aria-current={heard !== null ? "true" : undefined}
    >
      {heard !== null && spoken !== null ? (
        <SpokenText text={text} words={spoken} heard={heard} onWord={onWord} />
      ) : (
        text
      )}
    </span>
  );
});

type SpokenProps = { text: string; words: readonly Word[]; heard: Heard; onWord: () => void };

function SpokenText({ text, words, heard, onWord }: SpokenProps) {
  const read = useCallback((positionMs: number) => wordAt(words, positionMs), [words]);
  const said = usePosition(heard, read);
  useEffect(onWord, [onWord, said]);

  const word = said === null ? undefined : words[said];
  if (word === undefined) return text;
  return (
    <>
      {text.slice(0, word.start)}
      <span className={styles.word} data-word="">
        {text.slice(word.start, word.end)}
      </span>
      {text.slice(word.end)}
    </>
  );
}
