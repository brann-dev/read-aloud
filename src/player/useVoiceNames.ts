import { useQuery } from "@tanstack/react-query";

import { useBackend } from "../backend/context";
import { qualityQuery, voicesQuery } from "../backend/live";

/** What people see of a voice, by its id: also of one whose set is not in use. */
export function useVoiceNames(): (id: string) => string {
  const backend = useBackend();
  const { data: voices } = useQuery(voicesQuery(backend));
  const { data: quality } = useQuery(qualityQuery(backend.quality));
  const all = [...(voices ?? []), ...(quality?.levels ?? []).flatMap((level) => level.voices)];
  return (id) => all.find((voice) => voice.id === id)?.name ?? id;
}
