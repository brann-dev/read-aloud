import { useSuspenseQuery } from "@tanstack/react-query";
import { Navigate } from "@tanstack/react-router";

import { useStartSetup } from "../backend/actions";
import { useBackend } from "../backend/context";
import { setupQuery } from "../backend/live";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./Welcome.module.css";

export function Welcome() {
  const { data: setup } = useSuspenseQuery(setupQuery(useBackend()));
  const startSetup = useStartSetup();
  useWindowTitle(words.appName);

  // Get started leads here, and so does a backend that finds the voices on this computer
  // after the page has opened.
  if (setup.state !== "needed") return <Navigate to="/paste" replace />;

  return (
    <main className="title-page">
      <h1>{words.appName}</h1>
      <p className={styles.line}>
        <span className={styles.marked}>{words.welcome.lineMarked}</span>
        {words.welcome.lineRest}
      </p>
      <p className={styles.promise}>{words.welcome.promise}</p>
      <button className="press" type="button" onClick={startSetup}>
        {words.welcome.start}
      </button>
      <p className={styles.small}>{words.welcome.firstStep(setup.totalBytes)}</p>
    </main>
  );
}
