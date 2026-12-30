import { useQuery } from "@tanstack/react-query";

import { useBackend } from "../backend/context";
import { voiceQuery, voicesQuery } from "../backend/live";
import { words } from "../words";
import { BarSetting } from "./BarSetting";
import { VoiceList } from "./VoiceList";

export function VoiceSetting() {
  const backend = useBackend();
  const voices = useQuery(voicesQuery(backend));
  const voice = useQuery(voiceQuery(backend));
  const chosen = voices.data?.find(({ id }) => id === voice.data)?.name;
  return (
    <BarSetting name={words.player.voice} value={chosen}>
      <VoiceList />
    </BarSetting>
  );
}
