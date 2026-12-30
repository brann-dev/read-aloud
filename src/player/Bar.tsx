import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useId, useRef } from "react";

import { useBackend } from "../backend/context";
import { libraryQuery } from "../backend/live";
import { useOnVoiceCall, useVoiceCalls } from "../desk/voiceCalls";
import { useAnnouncement } from "../ui/announcer";
import { nothingHasFocus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./Bar.module.css";
import { announcement, voicesReady, waitingWords } from "./control";
import type { Control } from "./control";
import { KeepingUp } from "./KeepingUp";
import { MainButton } from "./MainButton";
import { QuietBar } from "./QuietBar";
import { SleepSetting } from "./SleepSetting";
import { SpeedSetting } from "./SpeedSetting";
import { Strip } from "./Strip";
import { Times } from "./Times";
import type { NowReading } from "./useNowReading";
import type { Transport } from "./useTransport";
import { VoiceSetting } from "./VoiceSetting";

type Props = {
  now: NowReading | null;
  transport: Transport;
  /** The document that is on the screen is the one that is read. */
  onScreen: boolean;
  /** The page above says what became of the voices. */
  saidAbove: boolean;
};

/** The foot of the window: what is being read, and everything that moves the voice. */
export function Bar({ now, transport, onScreen, saidAbove }: Props) {
  if (now === null) return <QuietBar saidAbove={saidAbove} />;
  return <ReadingBar now={now} transport={transport} onScreen={onScreen} />;
}

type ReadingBarProps = Pick<Props, "transport" | "onScreen"> & { now: NowReading };

function ReadingBar({ now, transport, onScreen }: ReadingBarProps) {
  const { reading, heard, control, chapter } = now;
  const line = chapter?.line ?? null;
  const calls = useVoiceCalls();
  const main = useRef<HTMLButtonElement>(null);
  const saysId = useId();
  const where = useWhere(now);
  const finished = heard.playback.state === "finished";
  const waiting = control.kind === "waiting";
  useAnnouncement(announcement(control, heard.playback.state), reading.id);

  // The play button has the focus when a document is opened, when the voices are ready, and
  // at the end, where it means "from the beginning".
  useEffect(() => {
    if (nothingHasFocus()) main.current?.focus({ preventScroll: true });
  }, [reading.id, finished, waiting]);
  useOnVoiceCall((call) => {
    if (call === "focus") main.current?.focus({ preventScroll: true });
  });

  return (
    <section className={styles.bar} aria-label={words.player.controls} data-on-screen={onScreen} data-kind={control.kind}>
      <Strip line={line} heard={heard} onSeek={voicesReady(control) ? transport.seek : null} />
      <KeepingUp waits={control.kind === "preparing"} />
      <Link
        className={styles.now}
        to="/read/$id"
        params={{ id: reading.id }}
        aria-label={words.player.showText(reading.title, where)}
        onClick={() => calls.tell("show")}
      >
        <span className={styles.title}>{reading.title}</span>
        <span className={styles.where}>{where}</span>
      </Link>
      <div className={styles.transport}>
        <StepButton step="back" control={control} transport={transport} />
        <div className={styles.centre}>
          {isRetry(control) && (
            <div id={saysId} className={styles.problem}>
              <ProblemText {...problemOf(control)} />
            </div>
          )}
          <MainButton ref={main} control={control} saysId={saysId} onPress={transport.press} />
          {!isRetry(control) && (
            <p id={saysId} className={styles.says} data-kind={control.kind}>
              {control.kind === "waiting" ? (
                <b>{words.setup.almostReady(control.doneBytes, control.totalBytes)}</b>
              ) : (
                <span>{line !== null && <Times line={line} heard={heard} />}</span>
              )}
              {control.kind === "preparing" && <b>{waitingWords(control.behind)}</b>}
            </p>
          )}
        </div>
        <StepButton step="forward" control={control} transport={transport} />
      </div>
      <div className={styles.options}>
        <SpeedSetting />
        <VoiceSetting />
        <SleepSetting chapters={chapter?.document.chapters.length ?? null} />
      </div>
    </section>
  );
}

type Retry = Extract<Control, { kind: "retry-setup" | "retry-play" }>;

function isRetry(control: Control): control is Retry {
  return control.kind === "retry-setup" || control.kind === "retry-play";
}

function problemOf(control: Retry) {
  const { problem } = control;
  return control.kind === "retry-setup" ? { problem, totalBytes: control.totalBytes } : { problem };
}

/** The line under the title: where the voice is in a book, and what it is otherwise. */
function useWhere({ reading, heard, chapter }: NowReading): string {
  const { data: library } = useSuspenseQuery(libraryQuery(useBackend()));
  const chapters = chapter?.document.chapters.length ?? 1;
  if (heard.playback.state === "finished") return words.library.finished;
  if (chapters > 1) return words.chapters.of(reading.chapter, chapters);
  const entry = library.entries.find(({ id }) => id === reading.id);
  return entry === undefined ? "" : words.library.from(entry);
}

type StepProps = { step: "back" | "forward"; control: Control; transport: Transport };

function StepButton({ step, control, transport }: StepProps) {
  // Its place is kept, so that Try again stands where Play did.
  if (isRetry(control)) return <span />;
  return (
    <button
      className={styles.step}
      type="button"
      // Not `disabled`: at the last sentence that would drop the focus out of the row.
      aria-disabled={!transport.can(step)}
      onClick={() => transport.go(step)}
    >
      <Icon name={step} />
      <span>{words.player[step]}</span>
    </button>
  );
}
