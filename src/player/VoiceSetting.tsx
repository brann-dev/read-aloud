import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { useBackend } from "../backend/context";
import { voiceQuery, voicesQuery } from "../backend/live";
import { words } from "../words";
import { BarSetting } from "./BarSetting";
import { VoiceList } from "./VoiceList";
import styles from "./VoiceList.module.css";

export function VoiceSetting() {
  const backend = useBackend();
  const voices = useQuery(voicesQuery(backend));
  const voice = useQuery(voiceQuery(backend));
  const chosen = voices.data?.find(({ id }) => id === voice.data)?.name;
  return (
    <BarSetting name={words.player.voice} value={chosen}>
      {(close) => (
        <>
          <VoiceList />
          {backend.quality !== null && (
            <footer className={styles.more}>
              <Link className="button little" to="/settings" search={{ to: "sets" }} onClick={close}>
                {words.quality.more}
              </Link>
              <p>{words.quality.moreAbout}</p>
            </footer>
          )}
        </>
      )}
    </BarSetting>
  );
}
