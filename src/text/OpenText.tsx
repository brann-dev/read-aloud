import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import { useMemo, useRef, useState } from "react";

import { isSounding, useListen } from "../backend/actions";
import { useBackend } from "../backend/context";
import { documentQuery } from "../backend/documents";
import { currentSentence } from "../backend/heard";
import { playbackQuery, readingQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { useSpeed } from "../backend/speed";
import type { Entry } from "../backend/types";
import { PageHead } from "../desk/PageHead";
import { useOnVoiceCall, useVoiceCalls } from "../desk/voiceCalls";
import { textSize } from "../settings/textSize";
import { TextSizes } from "../settings/TextSizes";
import { Icon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import { ChapterNav } from "./ChapterNav";
import { EndMatter } from "./EndMatter";
import { ReadingText } from "./ReadingText";
import styles from "./TextPage.module.css";
import { useFollow } from "./useFollow";

export type ReadyEntry = Extract<Entry, { state: "ready" }>;

type Props = {
  entry: ReadyEntry;
  /** It has had its chance to become the document that is read. */
  offered: boolean;
};

/** The chapter the listener was at, for a document that is not being read. */
function listenerAt({ progress }: ReadyEntry): number {
  return progress.state === "started" ? progress.chapter : 0;
}

export function OpenText({ entry, offered }: Props) {
  const { id, title } = entry;
  const backend = useBackend();
  const { data: reading } = useSuspenseQuery(readingQuery(backend));
  const { data: heard } = useSuspenseQuery(playbackQuery(backend));
  const listen = useListen();
  const calls = useVoiceCalls();
  const size = textSize.use();
  const speed = useSpeed();
  useWindowTitle(words.windowTitle(title));

  /** The chapter the voice is in, if this is what it reads. */
  const voiceAt = reading?.id === id ? reading.chapter : null;
  const [shown, setShown] = useState(voiceAt ?? listenerAt(entry));
  const { data, error, refetch } = useQuery(documentQuery(backend, id, shown));
  const document = useMemo(() => data && { ...data, title }, [data, title]);

  const text = useRef<HTMLElement>(null);
  const view = useRef<HTMLDivElement>(null);
  const { playback } = heard;
  const voiceHere = voiceAt !== null && document?.chapter === voiceAt && heard.chapter === voiceAt;
  const shownText = `${id}.${document?.chapter}`;
  const follow = useFollow(
    { text, view },
    shownText,
    voiceHere ? currentSentence(playback) : null,
    size,
  );

  // The voice goes on into the next chapter by itself, and the text with it: unless
  // somebody has turned to another chapter, or scrolled away in this one.
  const [voiceWasAt, setVoiceWasAt] = useState(voiceAt);
  if (voiceAt !== voiceWasAt) {
    setVoiceWasAt(voiceAt);
    if (voiceAt !== null && shown === voiceWasAt && !follow.away) setShown(voiceAt);
  }

  function goToVoice(): void {
    if (voiceAt === null) return;
    if (shown === voiceAt) return follow.goBack();
    follow.expectJump();
    setShown(voiceAt);
  }

  useOnVoiceCall((call) => {
    if (voiceAt === null || call === "focus") return;
    if (call === "show" || shown !== voiceAt) goToVoice();
    else follow.expectJump();
  });

  const chapters = document?.chapters ?? [];
  const started = voiceAt !== null && playback.state !== "idle";
  const elsewhere = started && playback.state !== "finished" && (follow.away || shown !== voiceAt);
  const length = words.player.length(entry.estimatedMs / speed);
  const lead = voiceAt === shown || !offered ? null : (
    <div className={styles.lead}>
      <button className="main-button" type="button" onClick={listenToThis}>
        <Icon name="play" />
        {voiceAt === null && shown === listenerAt(entry)
          ? words.text.listen
          : words.text.listenChapter}
      </button>
      {reading !== null && voiceAt === null && playback.state !== "finished" && (
        <span>{words.text.keepsPlace(reading.title)}</span>
      )}
      {listen.error !== null && <ProblemText problem={toProblem(listen.error)} />}
    </div>
  );

  function playFrom(sentence: number): void {
    follow.expectJump();
    // The chapter that is on the page: the next one may have been asked for already.
    listen.to(id, { chapter: document?.chapter ?? shown, sentence });
  }

  function listenToThis(): void {
    calls.tell("focus");
    // A chapter somebody has turned to is begun. Otherwise it goes on where it was left.
    if (voiceAt === null && shown === listenerAt(entry)) listen.to(id);
    else playFrom(0);
  }

  return (
    <main className={styles.page} aria-label={title}>
      <PageHead>
        {chapters.length > 1 && (
          <ChapterNav
            chapters={chapters}
            shown={shown}
            sounding={isSounding(playback) ? voiceAt : null}
            onShow={setShown}
          />
        )}
        <span className={styles.sizes}>
          <TextSizes />
        </span>
      </PageHead>
      <div key={shownText} ref={view} className={styles.scroll}>
        <div className={styles.column}>
          {error !== null && (
            <div className={styles.lead}>
              <ProblemText problem={toProblem(error)} />
              <button className="button" type="button" onClick={() => void refetch()}>
                {words.tryAgain}
              </button>
            </div>
          )}
          {document !== undefined && (
            <ReadingText
              document={document}
              source={words.library.fromAndLength(words.library.from(entry), length)}
              heard={voiceHere ? heard : null}
              size={size}
              text={text}
              onPlay={playFrom}
              onWord={follow.onWord}
              lead={lead}
            >
              {voiceHere && playback.state === "finished" ? (
                <EndMatter id={id} onListen={listen.to} />
              ) : (
                document.chapter + 1 < chapters.length && (
                  <button
                    className={styles.nextChapter}
                    type="button"
                    onClick={() => setShown(document.chapter + 1)}
                  >
                    <span className="small">{words.chapters.next}</span>
                    <span className={styles.nextTitle}>
                      {chapters[document.chapter + 1]?.title ??
                        words.chapters.unnamed(document.chapter + 1)}
                      <Icon name="right" />
                    </span>
                  </button>
                )
              )}
            </ReadingText>
          )}
        </div>
      </div>
      {elsewhere && (
        <button
          className={styles.goBack}
          type="button"
          onClick={() => {
            calls.tell("focus");
            goToVoice();
          }}
        >
          {words.text.backToReading}
        </button>
      )}
    </main>
  );
}
