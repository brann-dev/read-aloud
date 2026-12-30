import { useMutation, useSuspenseQuery } from "@tanstack/react-query";
import { useState } from "react";

import { updatesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import type { NewVersion, Updater } from "../backend/types";
import { useAnnouncement } from "../ui/announcer";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { isWaiting, UpdateNotice } from "./UpdateNotice";
import styles from "./Updates.module.css";

/** In Settings: the version that runs, a look for a newer one, and what came of the last look. */
export function CheckForUpdates({ updater }: { updater: Updater }) {
  const { data: updates } = useSuspenseQuery(updatesQuery(updater));
  const { version, newer } = updates;
  const look = useMutation({ mutationFn: () => updater.look() });
  const [asked, setAsked] = useState(false);
  // Only to somebody who has pressed the button. How far a download is would never end.
  useAnnouncement(asked && newer.state !== "fetching" ? answer(newer) : "");
  const isBusy = newer.state === "looking" || newer.state === "fetching";

  function check(): void {
    if (isBusy) return;
    setAsked(true);
    look.mutate();
  }

  const refused = look.error === null ? null : toProblem(look.error);
  const problem = newer.state === "failed" ? newer.problem : refused;
  return (
    <>
      <p>
        {words.appName}
        <br />
        {words.settings.version(version)}
      </p>
      {isWaiting(newer) && <UpdateNotice newer={newer} updater={updater} />}
      {!isWaiting(newer) && newer.state !== "off" && (
        <div className={styles.check}>
          <button className="button" type="button" aria-disabled={isBusy} onClick={check}>
            {words.updates.check}
          </button>
          {problem === null ? (
            newer.state !== "unknown" && <p>{answer(newer)}</p>
          ) : (
            <ProblemText problem={problem} says={words.updates.problem(problem.kind)} />
          )}
        </div>
      )}
    </>
  );
}

function answer(newer: NewVersion): string {
  switch (newer.state) {
    case "off":
    case "unknown":
      return "";
    case "looking":
      return words.updates.looking;
    case "newest":
      return words.updates.newest;
    case "fetching":
      return words.updates.fetching(newer.version, newer.doneBytes, newer.totalBytes);
    case "ready":
      return words.updates.ready(newer.version);
    case "restarting":
      return words.updates.restarting;
    case "by-hand":
      return newer.problem === null
        ? words.updates.out(newer.version)
        : words.updates.stuck(newer.version);
    case "failed":
      return words.updates.problem(newer.problem.kind);
  }
}
