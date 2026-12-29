import { useQuery, useSuspenseQuery } from "@tanstack/react-query";

import { useBackend } from "../backend/context";
import { setupQuery, voiceQuery, voicesQuery } from "../backend/live";
import { Pop } from "../ui/Pop";
import { words } from "../words";
import styles from "./Bar.module.css";
import { VoiceList } from "./VoiceList";

/** The voice in use, on a button that opens the list of all of them. */
export function VoiceSetting() {
  const backend = useBackend();
  const { data: setup } = useSuspenseQuery(setupQuery(backend));
  const voices = useQuery({ ...voicesQuery(backend), enabled: setup.state === "ready" });
  const voice = useQuery(voiceQuery(backend));
  const chosen = voices.data?.find(({ id }) => id === voice.data)?.name;
  // There is nothing to choose from until the voices have come.
  if (setup.state !== "ready") return null;
  return (
    <Pop
      title={words.player.voice}
      opens="above"
      buttonClass={styles.option}
      button={
        <>
          <span className={styles.value}>{chosen}</span>{" "}
          <span className={styles.name}>{words.player.voice}</span>
        </>
      }
    >
      <VoiceList />
    </Pop>
  );
}
