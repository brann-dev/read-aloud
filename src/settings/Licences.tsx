import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useId, useRef } from "react";
import type { KeyboardEvent } from "react";

import { useBackend } from "../backend/context";
import { licencesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { PageHead } from "../desk/PageHead";
import { nothingHasFocus } from "../ui/focus";
import { Icon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./Licences.module.css";

/** The licences of everything the app is made of, as the text that the installers carry. */
export function Licences() {
  const { data: text, error } = useQuery(licencesQuery(useBackend()));
  const titleId = useId();
  useWindowTitle(words.windowTitle(words.settings.licences));

  // The link that led here is gone, and the focus with it. There is one thing to do here.
  const page = useRef<HTMLPreElement>(null);
  useEffect(() => {
    if (text !== undefined && nothingHasFocus()) page.current?.focus();
  }, [text]);

  return (
    <main className={styles.page}>
      <PageHead>
        <Link className={`bare-button ${styles.back}`} to="/settings">
          <Icon name="back" />
          {words.settings.toSettings}
        </Link>
      </PageHead>
      <div className={styles.inner}>
        <h1 id={titleId}>{words.settings.licences}</h1>
        <p className={styles.lede}>{words.settings.licencesLede}</p>
        {error !== null && (
          <div role="alert">
            <ProblemText problem={{ kind: "other", detail: toProblem(error).detail }} />
          </div>
        )}
        {text !== undefined && (
          <pre
            ref={page}
            className={styles.text}
            role="region"
            aria-labelledby={titleId}
            tabIndex={0}
            onKeyDown={keepArrows}
          >
            {text}
          </pre>
        )}
      </div>
    </main>
  );
}

/** Up and down scroll this text, and are not the player's to change the speed with. */
function keepArrows(event: KeyboardEvent): void {
  if (event.key === "ArrowUp" || event.key === "ArrowDown") event.stopPropagation();
}
