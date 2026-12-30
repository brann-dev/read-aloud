/** The recorded samples of the voices: which one sounds, and starting and stopping them. */
import { queryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";

import { useBackend } from "./context";

/** The backend cannot be asked for it, and none sounds when the window opens. */
const sampleQuery = queryOptions<string | null>({
  queryKey: ["sample"],
  queryFn: () => null,
  initialData: null,
});

/** Hears of the samples for the whole window, however many lists of voices it shows. Once. */
export function useHearOfSamples(): void {
  const backend = useBackend();
  const client = useQueryClient();
  useEffect(
    () => backend.onSample((voiceId) => client.setQueryData(sampleQuery.queryKey, voiceId)),
    [backend, client],
  );
}

export type Samples = {
  /** The id of the voice whose sample sounds, or of the level of voice quality, or null. */
  sounding: string | null;
  play: (voiceId: string) => void;
  stop: () => void;
  /** Why the last one did not sound. */
  error: Error | null;
};

/**
 * For a list of voices, or of something else that has samples: `sample` plays the one of an id. What
 * it plays ends when the list goes away.
 */
export function useSamples(sample?: (id: string) => Promise<void>): Samples {
  const backend = useBackend();
  const client = useQueryClient();
  const { data: sounding } = useQuery(sampleQuery);
  const { mutate, error } = useMutation({
    mutationFn: (id: string) => (sample ?? backend.sample)(id),
  });
  // Nothing is lost if it cannot be stopped: it ends by itself after a few seconds.
  const stop = (): void => void backend.stopSample().catch(() => undefined);

  useEffect(
    () => () => {
      if ((client.getQueryData(sampleQuery.queryKey) ?? null) === null) return;
      backend.stopSample().catch(() => undefined);
    },
    [backend, client],
  );
  return { sounding, play: mutate, stop, error };
}
