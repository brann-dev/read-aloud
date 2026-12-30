import { useMutation, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent } from "react";

import { isSounding, openIfSilent } from "../backend/actions";
import { useBackend } from "../backend/context";
import { savingsQuery } from "../backend/live";
import { useSpeed } from "../backend/speed";
import type { Entry, Saver, Speed } from "../backend/types";
import { TimeLeft } from "../player/Times";
import type { NowReading } from "../player/useNowReading";
import { SaveSheet } from "../saving/SaveSheet";
import { Icon } from "../ui/Icon";
import { PlayingMark } from "../ui/PlayingMark";
import { Title } from "../ui/Title";
import { words } from "../words";
import { EntryProblem } from "./EntryProblem";
import type { FailedEntry } from "./failure";
import { RemoveQuestion } from "./RemoveQuestion";
import { RenameForm } from "./RenameForm";
import styles from "./Row.module.css";

type Props = {
  entry: Entry;
  /** What the player says of it, when it is the one that is read. */
  now: NowReading | null;
  /** It is the one on the page. */
  shown: boolean;
};

export function Row({ entry, now, shown }: Props) {
  if (entry.state === "failed") return <FailedRow entry={entry} shown={shown} />;
  return <OpenableRow entry={entry} now={now} shown={shown} />;
}

type Openable = Exclude<Entry, { state: "failed" }>;

function OpenableRow({ entry, now, shown }: Props & { entry: Openable }) {
  const backend = useBackend();
  const client = useQueryClient();
  const speed = useSpeed();
  const sounding = now !== null && isSounding(now.heard.playback);
  const finished = entry.state === "ready" && entry.progress.state === "finished";
  return (
    <li
      className={styles.row}
      data-shown={shown}
      data-state={finished ? "finished" : entry.state}
    >
      <Link
        className={styles.main}
        to="/read/$id"
        params={{ id: entry.id }}
        onClick={() => {
          // Showing it does this too, but it is on the page already.
          if (shown) void openIfSilent(backend, client, entry.id).catch(() => undefined);
        }}
      >
        {sounding && (
          <span className={styles.disc}>
            <PlayingMark />
          </span>
        )}
        <span className={styles.line}>
          <span className={styles.title}>
            <Title>{entry.title}</Title>
          </span>
          {entry.state === "ready" && (
            <span className={styles.length}>{words.player.length(entry.estimatedMs / speed)}</span>
          )}
        </span>
        <span className={styles.line}>
          <span className={styles.from}>{words.library.from(entry)}</span>
          <span className={styles.status}>
            <Status entry={entry} now={now} speed={speed} />
          </span>
        </span>
      </Link>
      <Changes entry={entry} />
      <Rule done={doneOf(entry)} />
    </li>
  );
}

type StatusProps = { entry: Openable; now: NowReading | null; speed: Speed };

/** Where the listener is in it: by the player's clock, when it is the one in the player. */
function Status({ entry, now, speed }: StatusProps) {
  if (entry.state === "reading") return words.library.readingIn;
  const { progress } = entry;
  if (now !== null && now.chapter !== null) {
    const { document, line } = now.chapter;
    const { length } = document.chapters;
    const playing = isSounding(now.heard.playback);
    if (playing && length > 1) return words.library.playingChapter(now.reading.chapter, length);
    if (length === 1 && (playing || progress.state === "started")) {
      return <TimeLeft line={line} heard={now.heard} playing={playing} />;
    }
  }
  switch (progress.state) {
    case "not-started":
      return words.library.notStarted;
    case "finished":
      return words.library.finished;
    case "started":
      return progress.chapters > 1
        ? words.chapters.of(progress.chapter, progress.chapters)
        : words.player.timeLeft(progress.leftMs / speed);
  }
}

function doneOf(entry: Entry): number {
  if (entry.state !== "ready") return 0;
  const { progress, estimatedMs } = entry;
  if (progress.state === "finished") return 1;
  if (progress.state === "not-started" || estimatedMs === 0) return 0;
  return Math.min(1, Math.max(0, 1 - progress.leftMs / estimatedMs));
}

/** The line under a row, filled as far as it has been listened to. */
function Rule({ done }: { done: number }) {
  const at: CSSProperties & { "--done": number } = { "--done": done };
  return <span className={styles.rule} style={at} />;
}

function FailedRow({ entry, shown }: { entry: FailedEntry; shown: boolean }) {
  return (
    <li className={styles.row} data-state="failed" data-shown={shown}>
      <div className={styles.main}>
        <div className={styles.line}>
          <span className={styles.title}>
            <Title>{entry.title}</Title>
          </span>
          <span className={styles.from}>
            {entry.kind === "web" ? words.library.link : words.library.from(entry)}
          </span>
        </div>
      </div>
      <div className={styles.problem}>
        <EntryProblem entry={entry} />
      </div>
      <Rule done={0} />
    </li>
  );
}

/** What can be done with it, behind three dots so that it is not in the way of listening. */
function Changes({ entry }: { entry: Openable }) {
  const [open, setOpen] = useState<"no" | "choice" | "rename" | "save" | "remove">("no");
  const { saver } = useBackend();
  const opener = useRef<HTMLButtonElement>(null);

  // At the foot of the list it would open out of sight.
  const choice = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (open === "choice") choice.current?.scrollIntoView({ block: "nearest" });
  }, [open]);

  function close(): void {
    setOpen("no");
    opener.current?.focus();
  }

  // On the three dots too, where the keyboard is right after they were pressed.
  function leave(event: KeyboardEvent): void {
    if (event.key !== "Escape" || open !== "choice") return;
    event.preventDefault();
    close();
  }

  return (
    <>
      <button
        ref={opener}
        className={styles.more}
        type="button"
        aria-label={words.library.more(entry.title)}
        aria-expanded={open !== "no"}
        onClick={() => setOpen(open === "no" ? "choice" : "no")}
        onKeyDown={leave}
      >
        <Icon name="more" />
      </button>
      {(open === "choice" || open === "remove") && (
        <div ref={choice} className={`${styles.actions} ${styles.choice}`} onKeyDown={leave}>
          {/* What it is called is not known for certain until it has been read in. */}
          {entry.state === "ready" && (
            <button className="button little" type="button" onClick={() => setOpen("rename")}>
              {words.library.rename}
            </button>
          )}
          {entry.state === "ready" && saver !== null && (
            <Save saver={saver} id={entry.id} onSave={() => setOpen("save")} onStopped={close} />
          )}
          <button className="button little" type="button" onClick={() => setOpen("remove")}>
            {words.library.remove}
          </button>
        </div>
      )}
      {open === "rename" && <RenameForm entry={entry} onDone={close} />}
      {open === "save" && saver !== null && (
        <SaveSheet saver={saver} id={entry.id} title={entry.title} onDone={close} />
      )}
      {open === "remove" && <RemoveQuestion entry={entry} onDone={close} />}
    </>
  );
}

type SaveProps = { saver: Saver; id: number; onSave: () => void; onStopped: () => void };

/** Save as MP3, and while that is under way the way to stop it. */
function Save({ saver, id, onSave, onStopped }: SaveProps) {
  const { data: savings } = useSuspenseQuery(savingsQuery(saver));
  const { mutate } = useMutation({ mutationFn: () => saver.stop(id), onSettled: onStopped });
  const isUnderWay = savings.some(
    (saving) => saving.id === id && (saving.state === "running" || saving.state === "waiting"),
  );
  return (
    <button
      className="button little"
      type="button"
      onClick={() => (isUnderWay ? mutate() : onSave())}
    >
      {isUnderWay ? words.saving.stopSaving : words.saving.save}
    </button>
  );
}
