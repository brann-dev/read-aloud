import { useQuery, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";

import { isSounding, speakIfSilent, useSetVoice } from "../backend/actions";
import { useBackend } from "../backend/context";
import { playbackQuery, readingQuery, setupQuery, voiceQuery, voicesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { Choices } from "../ui/Choices";
import { Icon } from "../ui/Icon";
import { PlayingMark } from "../ui/PlayingMark";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./VoiceList.module.css";

/** Every voice, to be chosen by hearing it: what is open is read in it at once. */
export function VoiceList() {
  const backend = useBackend();
  const client = useQueryClient();
  const { data: setup } = useSuspenseQuery(setupQuery(backend));
  const { data: reading } = useSuspenseQuery(readingQuery(backend));
  const { data: heard } = useSuspenseQuery(playbackQuery(backend));
  const voices = useQuery({ ...voicesQuery(backend), enabled: setup.state === "ready" });
  const voice = useQuery(voiceQuery(backend));
  const setVoice = useSetVoice();
  const sounding = reading !== null && isSounding(heard.playback);

  // While it reads, the backend says the sentence again in the new voice. While it does
  // not, the reading starts: nobody should have to look for a way to hear a voice.
  function choose(id: string): void {
    setVoice.mutate(id, { onSuccess: () => speakIfSilent(backend, client) });
  }

  const error = setVoice.error ?? voices.error ?? voice.error;
  return (
    <>
      {error !== null && (
        <div className={styles.note}>
          <ProblemText problem={toProblem(error)} />
        </div>
      )}
      {voices.data === undefined && setup.state !== "ready" && (
        <p className={styles.note}>{words.setup.notYet}</p>
      )}
      {voices.data !== undefined && (
        <>
          {reading !== null && <p className={styles.note}>{words.player.voiceHint}</p>}
          <Choices
            label={words.player.voice}
            choices={voices.data.map((one) => {
              const speaks = sounding && one.id === voice.data;
              return {
                id: one.id,
                name: one.name,
                about: words.player.voiceKind(one),
                note: speaks ? words.player.voiceNow : null,
                sign: (
                  <span className={styles.disc} data-speaks={speaks}>
                    {speaks ? <PlayingMark /> : <Icon name="play" />}
                  </span>
                ),
              };
            })}
            chosen={voice.data}
            onChoose={choose}
          />
        </>
      )}
    </>
  );
}
