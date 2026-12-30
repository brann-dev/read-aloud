import { useQuery, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";

import { isSounding, speakIfSilent, useSetVoice } from "../backend/actions";
import { useBackend } from "../backend/context";
import { playbackQuery, readingQuery, voiceQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import { VoiceChoices } from "./VoiceChoices";
import styles from "./VoiceList.module.css";

/** The voice that reads. Another one that is chosen is used at once. */
export function VoiceList() {
  const backend = useBackend();
  const client = useQueryClient();
  const { data: reading } = useSuspenseQuery(readingQuery(backend));
  const { data: heard } = useSuspenseQuery(playbackQuery(backend));
  const voice = useQuery(voiceQuery(backend));
  const setVoice = useSetVoice();
  const sounding = reading !== null && isSounding(heard.playback);

  // While it reads, the backend says the sentence again in the new voice. While it does
  // not, also after a sample has paused it, the reading goes on: nobody should have to look
  // for a way to hear a voice in what they are listening to.
  function choose(id: string): void {
    setVoice.mutate(id, { onSuccess: () => speakIfSilent(backend, client) });
  }

  const error = setVoice.error ?? voice.error;
  return (
    <>
      <div className={styles.note}>
        {error === null ? (
          <p>{words.player.voiceHint(reading !== null)}</p>
        ) : (
          <ProblemText problem={toProblem(error)} />
        )}
      </div>
      <VoiceChoices
        chosen={voice.data}
        onChoose={choose}
        reading={sounding ? (voice.data ?? null) : null}
      />
    </>
  );
}
