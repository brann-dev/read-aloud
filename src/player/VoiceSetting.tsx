import { useQuery, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";

import { speakIfSilent, useSetVoice } from "../backend/actions";
import { useBackend } from "../backend/context";
import { setupQuery, voiceQuery, voicesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { Choices } from "./Choices";
import { Setting } from "./Setting";
import styles from "./VoiceSetting.module.css";

export function VoiceSetting() {
  const backend = useBackend();
  const { data: setup } = useSuspenseQuery(setupQuery(backend));
  const voices = useQuery({ ...voicesQuery(backend), enabled: setup.state === "ready" });
  const voice = useQuery(voiceQuery(backend));
  const setVoice = useSetVoice();
  const client = useQueryClient();

  // While it reads, the backend says the sentence again in the new voice. While it does
  // not, the reading starts: nobody should have to look for a way to hear a voice.
  function choose(id: string): void {
    setVoice.mutate(id, { onSuccess: () => speakIfSilent(backend, client) });
  }

  const chosen = voices.data?.find(({ id }) => id === voice.data);
  const error = setVoice.error ?? voices.error ?? voice.error;
  return (
    <Setting label={words.player.voice} value={chosen?.name ?? null}>
      {error !== null && <ProblemText problem={toProblem(error)} />}
      {voices.data === undefined ? (
        setup.state !== "ready" && <p>{words.setup.notYet}</p>
      ) : (
        <>
          <p className={styles.hint}>{words.player.voiceHint}</p>
          <Choices
            label={words.player.voice}
            choices={voices.data.map((one) => ({
              id: one.id,
              name: one.name,
              about: words.player.voiceKind(one),
            }))}
            chosen={voice.data}
            onChoose={choose}
          />
        </>
      )}
    </Setting>
  );
}
