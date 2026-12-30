import { useMutation } from "@tanstack/react-query";

import type { NewVersion, Updater } from "../backend/types";
import { words } from "../words";
import styles from "./Updates.module.css";

/** The states in which there is something for the person to do, or it is being done. */
export type Waiting = Extract<NewVersion, { state: "ready" | "restarting" | "by-hand" }>;

export function isWaiting(newer: NewVersion): newer is Waiting {
  return newer.state === "ready" || newer.state === "restarting" || newer.state === "by-hand";
}

/** A newer version is there, and the one button that gets it. */
export function UpdateNotice({ newer, updater }: { newer: Waiting; updater: Updater }) {
  const restart = useMutation({ mutationFn: () => updater.restart() });
  const openPage = useMutation({ mutationFn: () => updater.openPage() });
  if (newer.state === "restarting") return <p className={styles.notice}>{words.updates.restarting}</p>;

  if (newer.state === "ready") {
    return (
      <div className={styles.notice}>
        <p>{words.updates.ready(newer.version)}</p>
        <button className="button little" type="button" onClick={() => restart.mutate()}>
          {words.updates.restart}
        </button>
      </div>
    );
  }
  const { version, problem } = newer;
  return (
    <div className={styles.notice}>
      <p>{problem === null ? words.updates.out(version) : words.updates.stuck(version)}</p>
      <button className="button little" type="button" onClick={() => openPage.mutate()}>
        {words.updates.get}
      </button>
      {openPage.isError && (
        <p className={styles.address} role="alert">
          {words.updates.noBrowser}
        </p>
      )}
    </div>
  );
}
