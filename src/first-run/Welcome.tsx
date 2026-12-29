import { useSuspenseQuery } from "@tanstack/react-query";
import { Navigate } from "@tanstack/react-router";
import { useState } from "react";

import { useStartSetup } from "../backend/actions";
import { useBackend } from "../backend/context";
import { setupQuery } from "../backend/live";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./FirstRun.module.css";
import { stepAfter } from "./steps";

export function Welcome() {
  const { data: setup } = useSuspenseQuery(setupQuery(useBackend()));
  const startSetup = useStartSetup();
  useWindowTitle(words.appName);

  // Get started leads on to the next step. A backend that finds the voices on this computer
  // after the page has opened ends the first run: it is not one.
  const [begun, setBegun] = useState(false);
  if (setup.state !== "needed") return <Navigate to={begun ? stepAfter("/welcome") : "/"} replace />;

  function begin(): void {
    setBegun(true);
    startSetup();
  }

  const { before, marked, after } = words.welcome.line;
  return (
    <main className={styles.page}>
      <div className={styles.inner}>
        <p className={styles.kicker}>{words.appName}</p>
        <h1 className={styles.line}>
          <span className={styles.spoken}>
            {before}
            <span className={styles.word}>{marked}</span>
            {after}
          </span>
        </h1>
        <p className={styles.promise}>{words.welcome.promise}</p>
        <button className={`main-button ${styles.go}`} type="button" autoFocus onClick={begin}>
          {words.welcome.start}
        </button>
        <p className="small">{words.welcome.firstStep(setup.totalBytes)}</p>
      </div>
    </main>
  );
}
