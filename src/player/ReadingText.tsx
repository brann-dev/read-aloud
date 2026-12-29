import { Fragment, memo, useMemo, useState } from "react";
import type { FocusEvent, KeyboardEvent, MouseEvent, RefObject } from "react";

import { currentSentence } from "../backend/heard";
import type { Heard } from "../backend/heard";
import type { Document } from "../backend/types";
import { words } from "../words";
import { layoutOf } from "./layout";
import type { Row } from "./layout";
import styles from "./ReadingText.module.css";
import { Sentence } from "./Sentence";
import { sentenceElement, sentenceIndexOf } from "./sentenceElement";
import { stepFrom } from "./steps";
import type { Step } from "./steps";
import type { TextSize } from "./textSize";
import { useMarginBar } from "./useMarginBar";

type Props = {
  document: Document;
  heard: Heard;
  size: TextSize;
  /** The element that holds the sentences, for the page to follow the voice with. */
  text: RefObject<HTMLElement | null>;
  onPlay: (sentence: number) => void;
  /** Another word is being spoken. */
  onWord: () => void;
};

export function ReadingText({ document, heard, size, text, onPlay, onWord }: Props) {
  const { heading, paragraphs } = useMemo(() => layoutOf(document), [document]);
  const guessedMs = useMemo(
    () => document.sentences.reduce((total, sentence) => total + sentence.estimatedMs, 0),
    [document],
  );
  const current = currentSentence(heard.playback);
  const bar = useMarginBar(text, current);

  // Tab comes in at the sentence being spoken. Once inside, it is where the arrows went.
  const [focused, setFocused] = useState<number | null>(null);
  const tabStop = focused ?? current ?? 0;

  function press(event: MouseEvent<HTMLElement>): void {
    const sentence = sentenceIndexOf(event.target);
    // The end of a selection is a click as well, and copying a line should not start it.
    if (sentence === null || window.getSelection()?.isCollapsed === false) return;
    onPlay(sentence);
  }

  function pressKey(event: KeyboardEvent<HTMLElement>): void {
    const from = sentenceIndexOf(event.target);
    if (from === null || event.altKey || event.ctrlKey || event.metaKey) return;
    if (event.key === "Enter") {
      event.preventDefault();
      if (!event.repeat) onPlay(from);
      return;
    }
    // A sentence pressed with the mouse has the focus but no ring around it. The arrows
    // then still move the voice, as they do everywhere else.
    if (!(event.target instanceof Element && event.target.matches(":focus-visible"))) return;
    const step = stepOf(event.key, event.shiftKey);
    if (step === null) return;
    event.preventDefault();
    const to = stepFrom(document.sentences, from, step);
    if (to !== null) sentenceElement(text.current, to)?.focus();
  }

  function leave(event: FocusEvent<HTMLElement>): void {
    if (!event.currentTarget.contains(event.relatedTarget)) setFocused(null);
  }

  const marks = { current, tabStop, heard, onWord };
  return (
    <article
      ref={text}
      className={styles.article}
      data-size={size}
      onClick={press}
      onKeyDown={pressKey}
      onFocus={(event) => setFocused(sentenceIndexOf(event.target))}
      onBlur={leave}
    >
      {bar !== null && <div className={styles.bar} style={bar} />}
      {heading.length === 0 ? (
        // A text without a title line is called by its first words: said to a screen
        // reader as the page's heading, and not shown above the text that repeats them.
        <h1 className="for-screen-readers">{document.title}</h1>
      ) : (
        <h1>
          <Sentences rows={heading} {...pick(marks, heading)} />
        </h1>
      )}
      <p className={styles.length}>{words.player.length(guessedMs)}</p>
      <div className={styles.text} role="group" aria-label={words.player.text}>
        {paragraphs.map((paragraph) => (
          <p key={paragraph[0]?.index}>
            <Sentences rows={paragraph} {...pick(marks, paragraph)} />
          </p>
        ))}
      </div>
    </article>
  );
}

type Marks = {
  current: number | null;
  tabStop: number | null;
  heard: Heard | null;
  onWord: () => void;
};

/**
 * Only what concerns these sentences: for all others the properties then stay as they were,
 * and of a long text one paragraph is drawn again when the voice moves on, not every one.
 */
function pick(marks: Marks, rows: readonly Row[]): Marks {
  const holds = (index: number | null): boolean => rows.some((row) => row.index === index);
  const spoken = holds(marks.current);
  return {
    current: spoken ? marks.current : null,
    tabStop: holds(marks.tabStop) ? marks.tabStop : null,
    heard: spoken ? marks.heard : null,
    onWord: marks.onWord,
  };
}

const Sentences = memo(function Sentences({
  rows,
  current,
  tabStop,
  heard,
  onWord,
}: Marks & { rows: readonly Row[] }) {
  return rows.map(({ index, text }, place) => (
    <Fragment key={index}>
      {place > 0 && " "}
      <Sentence
        index={index}
        text={text}
        tabStop={index === tabStop}
        heard={index === current ? heard : null}
        onWord={onWord}
      />
    </Fragment>
  ));
});

function stepOf(key: string, shift: boolean): Step | null {
  switch (key) {
    case "ArrowLeft":
      return shift ? "back-paragraph" : "back";
    case "ArrowRight":
      return shift ? "forward-paragraph" : "forward";
    case "ArrowUp":
      return "back";
    case "ArrowDown":
      return "forward";
    case "Home":
      return "first";
    case "End":
      return "last";
    default:
      return null;
  }
}
