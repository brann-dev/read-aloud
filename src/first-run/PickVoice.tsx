import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";

import { useSetVoice } from "../backend/actions";
import { useBackend } from "../backend/context";
import { voiceQuery, voicesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { VoiceChoices } from "../player/VoiceChoices";
import { ProblemText } from "../ui/ProblemText";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./PickVoice.module.css";
import { stepAfter } from "./steps";

/**
 * The voices are still on their way, but their samples came with the app. Pressing a voice
 * plays it and picks it: what "this voice" means on the button is the one just heard.
 */
export function PickVoice() {
  const backend = useBackend();
  const navigate = useNavigate();
  const { data: inUse } = useQuery(voiceQuery(backend));
  const { data: voices } = useQuery(voicesQuery(backend));
  const setVoice = useSetVoice();
  const [picked, setPicked] = useState<string | null>(null);
  const page = useRef<HTMLElement>(null);
  useWindowTitle(words.appName);

  // On the list, where the arrows go from voice to voice.
  const listed = voices !== undefined && inUse !== undefined;
  useEffect(() => {
    page.current?.querySelector<HTMLElement>("input:checked")?.focus({ preventScroll: true });
  }, [listed]);

  function goOn(): void {
    void navigate({ to: stepAfter("/voice") });
  }

  function use(event: FormEvent): void {
    event.preventDefault();
    if (picked === null || picked === inUse) goOn();
    else setVoice.mutate(picked, { onSuccess: goOn });
  }

  return (
    <main ref={page} className={styles.page}>
      <header className={styles.head}>
        <h1>{words.pickVoice.title}</h1>
        <p>{words.pickVoice.lede}</p>
      </header>
      {/* A form, so that Enter in the list is the button under it: there are twelve buttons
          between the two. */}
      <form className={styles.form} onSubmit={use}>
        <div className={styles.voices}>
          <VoiceChoices chosen={picked ?? inUse} onChoose={setPicked} hearingChooses />
        </div>
        <div className={styles.end}>
          <button className="main-button big" type="submit">
            {words.pickVoice.use}
          </button>
          {setVoice.error !== null && <ProblemText problem={toProblem(setVoice.error)} />}
        </div>
      </form>
    </main>
  );
}
