import { useQuery } from "@tanstack/react-query";

import { useBackend } from "../backend/context";
import { voicesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import { useSamples } from "../backend/samples";
import { Choices } from "../ui/Choices";
import { Icon } from "../ui/Icon";
import { PlayingMark } from "../ui/PlayingMark";
import { ProblemText } from "../ui/ProblemText";
import { words } from "../words";
import styles from "./VoiceChoices.module.css";

type Props = {
  chosen: string | undefined;
  onChoose: (id: string) => void;
  /** The voice that is reading just now. */
  reading?: string | null;
  /** Hearing a voice also chooses it, and the other way round: for a choice still to be confirmed. */
  hearingChooses?: boolean;
};

/** Every voice, each with a button that plays its sample. */
export function VoiceChoices({ chosen, onChoose, reading = null, hearingChooses = false }: Props) {
  const voices = useQuery(voicesQuery(useBackend()));
  const samples = useSamples();
  const error = samples.error ?? voices.error;

  function pressSample(id: string): void {
    if (id === samples.sounding) return samples.stop();
    samples.play(id);
    if (hearingChooses) onChoose(id);
  }

  function noteOn(id: string): string | null {
    if (id === samples.sounding) return words.player.samplePlaying;
    return id === reading ? words.player.voiceNow : null;
  }

  return (
    <>
      {error !== null && (
        <div className={styles.problem}>
          <ProblemText problem={toProblem(error)} />
        </div>
      )}
      {voices.data !== undefined && (
        <Choices
          label={words.player.voice}
          choices={voices.data.map((voice) => {
            const { id, name } = voice;
            const sounds = id === samples.sounding;
            return {
              id,
              name,
              about: words.player.voiceKind(voice),
              note: noteOn(id),
              button: (
                <button
                  className={styles.sample}
                  type="button"
                  data-sounds={sounds}
                  aria-label={sounds ? words.player.stopSample(name) : words.player.sample(name)}
                  onClick={() => pressSample(id)}
                >
                  {sounds ? <PlayingMark /> : <Icon name="play" />}
                </button>
              ),
            };
          })}
          chosen={chosen}
          onChoose={(id) => {
            onChoose(id);
            if (hearingChooses) samples.play(id);
          }}
        />
      )}
    </>
  );
}
