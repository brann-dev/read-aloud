import { useMutation, useSuspenseQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import type { CSSProperties, FocusEvent, ReactNode } from "react";

import { useBackend } from "../backend/context";
import { savingsQuery, setupQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import type { Problem, Saver, Saving } from "../backend/types";
import { nothingHasFocus } from "../ui/focus";
import { AlertIcon, Icon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { SaveSheet } from "./SaveSheet";
import styles from "./Savings.module.css";
import { useSavingNews } from "./useSavingNews";

/** What goes on comes first: in a low window the others are out of sight. */
const ORDER: readonly Saving["state"][] = ["running", "waiting", "failed", "stopped", "finished"];

/** What is being saved as MP3, at the foot of the library: in sight whatever is on the page. */
export function Savings({ saver }: { saver: Saver }) {
  const { data } = useSuspenseQuery(savingsQuery(saver));
  const savings = data.toSorted((one, other) => ORDER.indexOf(one.state) - ORDER.indexOf(other.state));
  const { data: setup } = useSuspenseQuery(setupQuery(useBackend()));
  const section = useRef<HTMLElement>(null);
  const [elsewhere, setElsewhere] = useState<Pick<Saving, "id" | "title"> | null>(null);
  useSavingNews(data);

  // A line that is cleared, or goes to the end, takes the focus with it. Then it goes back to that
  // line, or to the next one, or to what stands under them all.
  const lineWithFocus = useRef<string | null>(null);
  function noteFocus({ target }: FocusEvent): void {
    lineWithFocus.current = target.closest("li")?.dataset.id ?? null;
  }
  function noteLeaving({ target }: FocusEvent): void {
    // Whoever has gone elsewhere is left in peace.
    if (target.isConnected) lineWithFocus.current = null;
  }
  const lines = savings.map(({ id, state }) => `${id} ${state}`).join();
  useEffect(() => {
    if (lineWithFocus.current !== null && nothingHasFocus()) focusLine(lineWithFocus.current);
  }, [lines, elsewhere]);

  function focusLine(id: string): void {
    const own = section.current?.querySelector<HTMLElement>(`[data-id="${id}"] button`);
    const next = section.current?.querySelector<HTMLElement>("button");
    const under = section.current?.nextElementSibling;
    (own ?? next ?? (under instanceof HTMLElement ? under : null))?.focus();
  }

  /** What one that waits is waiting for. */
  function waitsFor(at: number): string {
    const ahead = savings
      .slice(0, at)
      .filter(({ state }) => state === "running" || state === "waiting").length;
    if (ahead > 0) return ahead === 1 ? words.saving.next : words.saving.later;
    return setup.state === "ready" ? words.saving.begins : words.saving.waitsForVoices;
  }

  return (
    <>
      <section
        ref={section}
        className={styles.savings}
        aria-label={words.saving.list}
        hidden={savings.length === 0}
        onFocus={noteFocus}
        onBlur={noteLeaving}
      >
        <ul role="list">
          {savings.map((saving, at) => (
            <Line
              key={saving.id}
              saver={saver}
              saving={saving}
              waitsFor={waitsFor(at)}
              // Said once, when there is nothing else to look after.
              saysWhatNow={at === 0}
              onElsewhere={() => setElsewhere(saving)}
            />
          ))}
        </ul>
      </section>
      {elsewhere !== null && (
        <SaveSheet
          saver={saver}
          id={elsewhere.id}
          title={elsewhere.title}
          onDone={() => {
            // The button that opened it has gone, if something came of it.
            lineWithFocus.current = `${elsewhere.id}`;
            setElsewhere(null);
          }}
        />
      )}
    </>
  );
}

/** For want of which another folder is of no use. */
const NEEDS_THE_CARD: ReadonlySet<Problem["kind"]> = new Set(["no-card", "card-busy", "card-trouble"]);

type LineProps = {
  saver: Saver;
  saving: Saving;
  waitsFor: string;
  saysWhatNow: boolean;
  onElsewhere: () => void;
};

function Line({ saver, saving, waitsFor, saysWhatNow, onElsewhere }: LineProps) {
  const { id, title } = saving;
  const act = useMutation({ mutationFn: (what: "stop" | "carryOn" | "dismiss" | "show") => saver[what](id) });
  const goesOn = saving.state === "waiting" || saving.state === "running";
  // The button that is pressed stays the same one, so that the keyboard does not lose it.
  const main = mainAction(saving);
  return (
    <li className={styles.line} data-id={id} data-goes-on={goesOn}>
      <div className={styles.what}>
        <p className={styles.title}>{title}</p>
        <Says saving={saving} waitsFor={waitsFor} />
        {saving.state === "finished" && saysWhatNow && (
          <p className="small">{words.saving.takeAlong(saving)}</p>
        )}
        {act.error !== null && (
          <div role="alert">
            <Trouble problem={toProblem(act.error)} title={title} />
          </div>
        )}
      </div>
      <div className={styles.actions}>
        <button
          className="button little"
          type="button"
          aria-label={main.name(title)}
          onClick={() => act.mutate(main.does)}
        >
          {main.label}
        </button>
        {saving.state === "failed" && !NEEDS_THE_CARD.has(saving.problem.kind) && (
          <button
            className="button little"
            type="button"
            aria-label={words.saving.otherFolderFor(title)}
            onClick={onElsewhere}
          >
            {words.saving.otherFolder}
          </button>
        )}
      </div>
      {!goesOn && (
        <button
          className={styles.clear}
          type="button"
          aria-label={words.saving.clear(title)}
          onClick={() => act.mutate("dismiss")}
        >
          <Icon name="close" />
        </button>
      )}
      {saving.state === "running" && <Rule saving={saving} />}
    </li>
  );
}

type Action = {
  does: "stop" | "carryOn" | "show";
  label: string;
  /** With what it is about, for whoever does not see the line it stands in. */
  name: (title: string) => string;
};

function mainAction({ state }: Saving): Action {
  switch (state) {
    case "waiting":
    case "running":
      return { does: "stop", label: words.saving.stop, name: words.saving.stopIt };
    case "stopped":
      return { does: "carryOn", label: words.saving.carryOn, name: words.saving.carryOnWith };
    case "failed":
      return { does: "carryOn", label: words.tryAgain, name: words.saving.tryAgainWith };
    case "finished":
      return { does: "show", label: words.saving.show, name: words.saving.showIt };
  }
}

function Says({ saving, waitsFor }: { saving: Saving; waitsFor: string }): ReactNode {
  switch (saving.state) {
    case "waiting":
      return <p>{waitsFor}</p>;
    case "running":
      return (
        <>
          <p>{words.saving.chapter(saving, saving.chapter)}</p>
          {saving.leftMs !== null && <p>{words.saving.left(saving.leftMs)}</p>}
        </>
      );
    case "stopped":
      return <p>{words.saving.stopped(saving)}</p>;
    case "failed":
      return <Trouble problem={saving.problem} title={saving.title} />;
    case "finished":
      return <p>{words.saving.finished(saving, saving.audioMs)}</p>;
  }
}

function Trouble({ problem, title }: { problem: Problem; title: string }) {
  return (
    <div className={styles.trouble}>
      <AlertIcon />
      <ProblemText problem={problem} says={words.saving.problem(problem.kind, title)} />
    </div>
  );
}

/** Filled as far as it is saved. */
function Rule({ saving }: { saving: Extract<Saving, { state: "running" }> }) {
  const { title, chapter, doneMs, wholeMs, leftMs } = saving;
  const done = wholeMs === 0 ? 0 : Math.min(1, doneMs / wholeMs);
  const at: CSSProperties & { "--done": number } = { "--done": done };
  const says = words.saving.chapter(saving, chapter);
  return (
    <span
      className={styles.rule}
      style={at}
      role="progressbar"
      aria-label={title}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(done * 100)}
      aria-valuetext={leftMs === null ? says : `${says}. ${words.saving.left(leftMs)}`}
    />
  );
}
