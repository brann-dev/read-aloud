import { useQuery, useSuspenseQuery } from "@tanstack/react-query";

import { useSetVoice } from "../backend/actions";
import { useBackend } from "../backend/context";
import { setupQuery, voiceQuery, voicesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { Choices } from "./Choices";
import { Setting } from "./Setting";

export function VoiceSetting() {
  const backend = useBackend();
  const { data: setup } = useSuspenseQuery(setupQuery(backend));
  const voices = useQuery({ ...voicesQuery(backend), enabled: setup.state === "ready" });
  const voice = useQuery(voiceQuery(backend));
  const setVoice = useSetVoice();

  const chosen = voices.data?.find(({ id }) => id === voice.data);
  const error = setVoice.error ?? voices.error ?? voice.error;
  return (
    <Setting label={words.player.voice} value={chosen?.name ?? null}>
      {error !== null && <ProblemText problem={toProblem(error)} />}
      {voices.data === undefined ? (
        setup.state !== "ready" && <p>{words.setup.notYet}</p>
      ) : (
        <Choices
          label={words.player.voice}
          choices={voices.data.map((one) => ({
            id: one.id,
            name: one.name,
            about: words.player.voiceKind(one),
          }))}
          chosen={voice.data}
          onChoose={(id) => setVoice.mutate(id)}
        />
      )}
    </Setting>
  );
}
