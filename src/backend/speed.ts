/**
 * How fast the voice reads. Every guess at a length that the backend sends is at normal
 * speed: whatever shows a time divides it by this.
 */
import { queryOptions, useMutation, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";

import { useBackend } from "./context";
import type { Heard } from "./heard";
import { keys } from "./live";
import { SPEEDS } from "./types";
import type { Backend, Speed } from "./types";

export function speedQuery(backend: Backend) {
  return queryOptions({ queryKey: ["speed"], queryFn: () => backend.speed() });
}

export function useSpeed(): Speed {
  return useSuspenseQuery(speedQuery(useBackend())).data;
}

/** One step faster or slower; the same speed at either end. */
export function nextSpeed(speed: Speed, by: 1 | -1): Speed {
  return SPEEDS[SPEEDS.indexOf(speed) + by] ?? speed;
}

/** Shows the choice at once. If the backend objects, asks it how fast it reads now. */
export function useSetSpeed() {
  const backend = useBackend();
  const client = useQueryClient();
  const { queryKey } = speedQuery(backend);
  return useMutation({
    mutationFn: (speed: Speed) => backend.setSpeed(speed),
    onMutate: (speed) => {
      client.setQueryData(queryKey, speed);
      // How long the sentences took was measured at the last speed. The guesses, divided by
      // the new one, are nearer to how long they will take.
      client.setQueryData<Heard>(keys.playback, (before) => before && { ...before, durations: new Map() });
    },
    // A speed that is in use but could not be written down for the next start is an error too.
    onError: () => client.invalidateQueries({ queryKey }),
  });
}
