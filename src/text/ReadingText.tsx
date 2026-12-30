import { Fragment, memo, useMemo, useState } from "react";
import type { FocusEvent, KeyboardEvent, MouseEvent, ReactNode, RefObject } from "react";

import { currentSentence } from "../backend/heard";
import type { Heard } from "../backend/heard";
import type { Document } from "../backend/types";
import { stepFrom } from "../player/steps";
import type { Step } from "../player/steps";
import type { TextSize } from "../settings/textSize";
import { words } from "../words";
import { beginsWithTitle, layoutOf } from "./layout";
import type { Row } from "./layout";
import styles from "./ReadingText.module.css";
import { Sentence } from "./Sentence";
import { sentenceElement, sentenceIndexOf } from "./sentenceElement";

type Props = {
  /** The chapter that is shown, under the title the library has for the whole. */
  document: Document;
  /** Where it is from and how long it is. */
  source: string;
  size: TextSize;
  /** Where the voice is, if it is in this chapter. */
  heard: Heard | null;
  /** The element that holds the sentences, for the page to follow the voice with. */
  text: RefObject<HTMLElement | null>;
  onPlay: (sentence: number) => void;
  /** Another word is being spoken. */
  onWord: () => void;
  /** Between the head and the text. */
  lead: ReactNode;
  /** After the last line. */
  children: ReactNode;
};

export function ReadingText(props: Props) {
  const { document, source, size, heard, text, onPlay, onWord, lead, children } = props;
  const book = document.chapters.length > 1;
  const chapterTitle = document.chapters[document.chapter]?.title ?? null;
  // The line the text may begin with: the chapter's title in a book, and otherwise its own.
  const { heading, paragraphs } = useMemo(
    () => layoutOf(book ? { ...document, title: chapterTitle ?? "" } : document),
    [book, chapterTitle, document],
  );
  const headings = useMemo(() => new Set(document.headings), [document.headings]);
  const current = heard === null ? null : currentSentence(heard.playback);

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
  const spokenHeading = heading.length > 0 && <Sentences rows={heading} {...pick(marks, heading)} />;
  const repeated = !book && !spokenHeading && beginsWithTitle(document);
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
      {/* A text without a title line is called by its first words: said to a screen reader
          as the page's heading, and not shown above the text that repeats them. */}
      <h1 className={repeated ? "for-screen-readers" : undefined}>
        {(!book && spokenHeading) || document.title}
      </h1>
      <p className={styles.source}>{source}</p>
      {lead}
      {book && (
        <h2 className={styles.chapter}>
          {spokenHeading || chapterTitle || words.chapters.unnamed(document.chapter)}
        </h2>
      )}
      <div className={styles.text} role="group" aria-label={words.text.text}>
        {paragraphs.map((rows) => {
          const first = rows[0]?.index ?? 0;
          const isHeading = headings.has(document.sentences[first]?.paragraph ?? -1);
          // Under the title of a book comes that of the chapter.
          const Line = !isHeading ? "p" : book ? "h3" : "h2";
          return (
            <Line key={first}>
              <Sentences rows={rows} {...pick(marks, rows)} />
            </Line>
          );
        })}
      </div>
      {children}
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
