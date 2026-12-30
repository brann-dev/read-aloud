import { useMutation, useQuery } from "@tanstack/react-query";
import { useEffect, useId, useRef } from "react";
import type { Ref } from "react";

import { useBackend } from "../backend/context";
import { savingPlanQuery, voicesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import type { Problem, Saver, SavingPlan } from "../backend/types";
import { useAnnounce } from "../ui/announcer";
import { AlertIcon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./SaveSheet.module.css";

type Props = {
  saver: Saver;
  /** The document's number and title. */
  id: number;
  title: string;
  onDone: () => void;
};

/** What saving a document as MP3 comes to, before anything of it is done. */
export function SaveSheet({ saver, id, title, onDone }: Props) {
  const announce = useAnnounce();
  const dialog = useRef<HTMLDialogElement>(null);
  const main = useRef<HTMLButtonElement>(null);
  const other = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const { data: plan, error, refetch } = useQuery(savingPlanQuery(saver, id));

  const choose = useMutation({
    mutationFn: () => saver.chooseFolder(words.saving.folderWindow),
    onSuccess: async (chosen) => {
      if (chosen) await refetch();
    },
  });
  const start = useMutation({
    mutationFn: () => saver.start(id),
    onSuccess: () => {
      announce(words.saving.announce.begun(title));
      dialog.current?.close();
    },
  });
  const show = useMutation({
    mutationFn: () => saver.showPlanned(id),
    onSuccess: () => dialog.current?.close(),
  });
  const refused = error ?? choose.error ?? start.error ?? show.error;

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  // One press is enough, where nothing is in the way: the keyboard is on what comes next.
  const inTheWay = plan === undefined ? undefined : plan.problem !== null;
  useEffect(() => {
    if (inTheWay === undefined) return;
    (inTheWay ? other : main).current?.focus();
  }, [inTheWay]);

  const isAllThere = plan !== undefined && plan.problem === null && plan.there === plan.chapters;
  const able = plan !== undefined && !inTheWay && !start.isPending;

  function press(): void {
    if (isAllThere) show.mutate();
    else if (able) start.mutate();
    else other.current?.focus();
  }

  return (
    <dialog
      ref={dialog}
      className={styles.sheet}
      aria-labelledby={titleId}
      // Escape closes it by itself: nothing has been done.
      onClose={onDone}
    >
      <h2 id={titleId}>{words.saving.title(title)}</h2>
      <div>
        {plan === undefined && error === null && (
          <p className={styles.looking}>{words.saving.looking}</p>
        )}
        {plan !== undefined && (
          <Plan
            plan={plan}
            problem={plan.problem}
            onChoose={() => choose.mutate()}
            choosing={choose.isPending}
            other={other}
          />
        )}
        {refused !== null && <Refused problem={toProblem(refused)} name={plan?.name ?? title} />}
      </div>
      <div className={styles.answers}>
        <button className="button" type="button" onClick={() => dialog.current?.close()}>
          {words.cancel}
        </button>
        {/* Not `disabled`, which would take it out of the tab order. */}
        <button
          ref={main}
          className="main-button"
          type="button"
          aria-disabled={!able && !isAllThere}
          onClick={press}
        >
          {isAllThere ? words.saving.show : verb(plan)}
        </button>
      </div>
    </dialog>
  );
}

/** What the main button does, in a word. */
function verb(plan: SavingPlan | undefined): string {
  if (plan === undefined || plan.problem !== null) return words.saving.start;
  if (plan.replaces !== null) return words.saving.replace(plan.replaces.files);
  return plan.there > 0 ? words.saving.carryOn : words.saving.start;
}

type PlanProps = {
  plan: SavingPlan;
  problem: Problem | null;
  onChoose: () => void;
  choosing: boolean;
  other: Ref<HTMLButtonElement>;
};

function Plan({ plan, problem, onChoose, choosing, other }: PlanProps) {
  const { data: voices } = useQuery(voicesQuery(useBackend()));
  const nameOf = (voice: string): string => voices?.find(({ id }) => id === voice)?.name ?? voice;
  const { folder, there, chapters, replaces } = plan;
  const isAllThere = there === chapters;
  return (
    <>
      {problem === null && <p className={styles.makes}>{words.saving.makes(plan)}</p>}
      <dl className={styles.facts}>
        <dt>{words.saving.where}</dt>
        <dd>
          <b>{folder.name}</b>
          {/* A whole disk has no other name than its path. */}
          {folder.path !== folder.name && <span className="small">{folder.path}</span>}
          <button
            ref={other}
            className="button little"
            type="button"
            aria-disabled={choosing}
            onClick={() => {
              if (!choosing) onChoose();
            }}
          >
            {words.saving.otherFolder}
          </button>
        </dd>
        {problem === null && !isAllThere && (
          <>
            <dt>{words.saving.voice}</dt>
            <dd>
              {words.saving.atNormalSpeed(nameOf(plan.voice))}
              <span className="small">{words.saving.voiceNote(plan.level)}</span>
            </dd>
            <dt>{words.saving.length}</dt>
            <dd>{words.saving.lengthAndRoom(plan.estimatedMs, plan.bytes)}</dd>
            <dt>{words.saving.takes}</dt>
            <dd>
              {plan.takesMs === null
                ? words.saving.takesUnknown(plan.estimatedMs)
                : words.saving.takesAbout(plan.takesMs)}
              <span className="small">{words.saving.meanwhile}</span>
            </dd>
          </>
        )}
      </dl>
      {problem !== null && <Refused problem={problem} name={plan.name} />}
      {problem === null && there > 0 && (
        <p className={styles.note}>
          {isAllThere ? words.saving.allThere(plan) : words.saving.someThere(plan)}
        </p>
      )}
      {problem === null && replaces !== null && (
        <p className={styles.note}>
          {words.saving.replaces(
            replaces.files,
            replaces.voices.filter((voice) => voice !== plan.voice).map(nameOf),
            replaces.levels.filter((level) => level !== plan.level),
          )}
        </p>
      )}
    </>
  );
}

function Refused({ problem, name }: { problem: Problem; name: string }) {
  return (
    <div className={styles.refused} role="alert">
      <AlertIcon />
      <ProblemText problem={problem} says={words.saving.problem(problem.kind, name)} />
    </div>
  );
}
