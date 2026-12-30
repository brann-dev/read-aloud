import { useQuery } from "@tanstack/react-query";

import { updatesQuery } from "../backend/live";
import type { Updater } from "../backend/types";
import { isWaiting, UpdateNotice } from "./UpdateNotice";
import styles from "./Updates.module.css";

/**
 * At the foot of the library, and only when a newer version is there to be had. Looking for one,
 * and what goes wrong with it, is said in Settings. It is not read out either: it comes while
 * somebody may be listening.
 */
export function UpdateLine({ updater }: { updater: Updater }) {
  const { data: updates } = useQuery(updatesQuery(updater));
  if (updates === undefined || !isWaiting(updates.newer)) return null;
  return (
    <div className={styles.line}>
      <UpdateNotice newer={updates.newer} updater={updater} />
    </div>
  );
}
