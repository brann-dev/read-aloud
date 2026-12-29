import { useSuspenseQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";

import { useStartSetup } from "../backend/actions";
import { useBackend } from "../backend/context";
import { setupQuery } from "../backend/live";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./Welcome.module.css";

export function Welcome() {
  const { data: setup } = useSuspenseQuery(setupQuery(useBackend()));
  const startSetup = useStartSetup();
  const navigate = useNavigate();
  useWindowTitle(words.appName);

  function start(): void {
    startSetup();
    void navigate({ to: "/paste", replace: true });
  }

  return (
    <main className="title-page">
      <h1>{words.appName}</h1>
      <p className={styles.line}>
        <span className={styles.marked}>{words.welcome.lineMarked}</span>
        {words.welcome.lineRest}
      </p>
      <p className={styles.promise}>{words.welcome.promise}</p>
      <button className="press" type="button" onClick={start}>
        {words.welcome.start}
      </button>
      {setup.state === "needed" && (
        <p className={styles.small}>{words.welcome.firstStep(setup.totalBytes)}</p>
      )}
    </main>
  );
}
