import { useQuery, useSuspenseQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";

import { useOpen, useStartSetup } from "../backend/actions";
import { useBackend } from "../backend/context";
import { stillFetching } from "../backend/fetched";
import { openedQuery, setupQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import type { Setup } from "../backend/types";
import { useAnnouncement } from "../ui/announcer";
import { ProblemText } from "../ui/ProblemText";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import { hasWords } from "./hasWords";
import styles from "./Paste.module.css";
import { SetupLine } from "./SetupLine";

export function Paste() {
  const { data: setup } = useSuspenseQuery(setupQuery(useBackend()));
  const { data: opened } = useQuery(openedQuery);
  const open = useOpen();
  const startSetup = useStartSetup();
  const navigate = useNavigate();

  const [text, setText] = useState(opened?.text ?? "");
  const [refused, setRefused] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);

  const readable = hasWords(text);
  const showReason = refused || (text !== "" && !readable);
  const problem = open.isError ? toProblem(open.error) : null;

  // Whether there was anything to wait for: "The voices are ready" is news only then.
  const [waited] = useState(() => stillFetching(setup));
  useWindowTitle(words.appName);
  useAnnouncement(
    showReason
      ? words.paste.noWords
      : problem !== null
        ? words.problem(problem.kind, null)
        : setupAnnouncement(setup, waited),
  );
  useEffect(() => {
    // The last text is still there, selected: pasting or typing replaces it, and somebody
    // who came back by mistake has lost nothing.
    box.current?.focus();
    box.current?.select();
  }, []);

  function listen(event: FormEvent): void {
    event.preventDefault();
    if (open.isPending) return;
    if (!readable) {
      setRefused(true);
      return;
    }
    open.mutate(text, {
      onSuccess: (document) => {
        if (document.sentences.length === 0) setRefused(true);
        else void navigate({ to: "/player" });
      },
    });
  }

  function change(next: string): void {
    // An emptied box says why it cannot be listened to; one never touched does not.
    setRefused(next === "");
    setText(next);
  }

  return (
    <div className={styles.page}>
      <main className={styles.main}>
        <h1>{words.paste.title}</h1>
        <form className={styles.form} onSubmit={listen}>
          <label htmlFor="text">{words.paste.text}</label>
          <textarea
            id="text"
            ref={box}
            value={text}
            spellCheck={false}
            onChange={(event) => change(event.target.value)}
          />
          <div className={styles.end}>
            {/* Not `disabled`: that would take it out of the tab order, with its reason. */}
            <button
              className="press"
              type="submit"
              aria-disabled={!readable || open.isPending}
              aria-describedby="why-not"
            >
              {words.paste.listen}
            </button>
            <p id="why-not" className={styles.reason}>
              {showReason && words.paste.noWords}
            </p>
          </div>
          {problem !== null && <ProblemText problem={problem} />}
        </form>
      </main>
      <SetupLine setup={setup} onRetry={startSetup} />
    </div>
  );
}

/** That the download has failed, or that it is done: not the megabytes in between. */
function setupAnnouncement(setup: Setup, waited: boolean): string {
  if (setup.state === "failed") return words.problem(setup.problem.kind, setup.totalBytes);
  return setup.state === "ready" && waited ? words.setup.done : "";
}
