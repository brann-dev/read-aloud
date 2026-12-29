import { useSuspenseQuery } from "@tanstack/react-query";
import { useState } from "react";
import type { CSSProperties } from "react";

import { useStartSetup } from "../backend/actions";
import { useBackend } from "../backend/context";
import { fetchedShare, stillFetching } from "../backend/fetched";
import { libraryQuery, setupQuery } from "../backend/live";
import type { Setup } from "../backend/types";
import { useAnnouncement } from "../ui/announcer";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./Bar.module.css";

/** The foot of the window before there is anything to play: how the voices are coming on. */
export function QuietBar() {
  const backend = useBackend();
  const { data: setup } = useSuspenseQuery(setupQuery(backend));
  const { data: library } = useSuspenseQuery(libraryQuery(backend));
  const startSetup = useStartSetup();
  // Whether there was anything to wait for: "The voices are ready" is news only then.
  const [waited, setWaited] = useState(false);
  if (!waited && setup.state === "downloading" && stillFetching(setup)) setWaited(true);
  useAnnouncement(setupNews(setup, waited));

  // With an empty library the page above says it, larger, with its button.
  const failedHere = setup.state === "failed" && library.entries.length > 0;
  return (
    <section
      className={styles.quiet}
      aria-label={words.player.controls}
      data-empty={setup.state === "needed" || setup.state === "ready"}
    >
      {(setup.state === "downloading" || setup.state === "failed") && <Fetched setup={setup} />}
      {failedHere ? (
        <>
          <ProblemText problem={setup.problem} totalBytes={setup.totalBytes} />
          <button className="main-button" type="button" onClick={startSetup}>
            {words.tryAgain}
          </button>
        </>
      ) : (
        <p>{setupWords(setup)}</p>
      )}
    </section>
  );
}

type Underway = Extract<Setup, { state: "downloading" | "failed" }>;

function Fetched({ setup }: { setup: Underway }) {
  const share = fetchedShare(setup);
  // Everything is here, and the voices are only being opened: a line with no end to it.
  if (share === 1) return null;
  const at: CSSProperties & { "--at": string } = { "--at": `${100 * share}%` };
  return (
    <div
      className={styles.fetched}
      role="progressbar"
      aria-label={words.setup.progressName}
      aria-valuenow={Math.round(100 * share)}
      style={at}
    />
  );
}

function setupWords(setup: Setup): string {
  switch (setup.state) {
    case "needed":
    case "ready":
      return words.player.empty;
    case "downloading":
      return stillFetching(setup)
        ? words.setup.progress(setup.doneBytes, setup.totalBytes)
        : words.setup.almostReady(setup.doneBytes, setup.totalBytes);
    case "failed":
      return words.setup.stopped(setup.doneBytes, setup.totalBytes);
  }
}

/** That the download has failed, or that it is done: not the megabytes in between. */
function setupNews(setup: Setup, waited: boolean): string {
  if (setup.state === "failed") return words.problem(setup.problem.kind, setup.totalBytes);
  return setup.state === "ready" && waited ? words.setup.done : "";
}
