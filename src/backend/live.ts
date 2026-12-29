/**
 * What the backend owns, kept in the query cache: asked for once, and from then on replaced
 * by what the backend sends. Nothing asks again on a timer.
 */
import { QueryClient, queryOptions } from "@tanstack/react-query";
import type { QueryFunctionContext } from "@tanstack/react-query";

import { hear } from "./heard";
import type { Heard } from "./heard";
import type { Backend, Document, Setup, Unsubscribe } from "./types";

/** The document in the player, with the text it was made from. */
export type Opened = { text: string; document: Document };

export const keys = {
  setup: ["setup"],
  playback: ["playback"],
  voices: ["voices"],
  voice: ["voice"],
  opened: ["opened"],
} as const;

export function createQueryClient(): QueryClient {
  // The backend is on this computer: "always" keeps TanStack Query from waiting for an
  // internet connection, and an answer stays right until the backend sends another.
  return new QueryClient({
    defaultOptions: {
      queries: { networkMode: "always", staleTime: Infinity, gcTime: Infinity, retry: false },
      mutations: { networkMode: "always", retry: false },
    },
  });
}

/** Puts every change the backend sends into the cache. Call it once, before the first query. */
export function connect(backend: Backend, client: QueryClient): Unsubscribe {
  const stopSetup = backend.onSetup((setup) => client.setQueryData<Setup>(keys.setup, setup));
  const stopPlayback = backend.onPlayback((playback) => {
    const now = performance.now();
    client.setQueryData<Heard>(keys.playback, (before) => hear(before, playback, now));
  });
  return () => {
    stopSetup();
    stopPlayback();
  };
}

/** A change that came while the question was under way is newer than its answer, and wins. */
function newest<State>({ client, queryKey }: QueryFunctionContext, answer: State): State {
  return client.getQueryData<State>(queryKey) ?? answer;
}

/** Only ever put there by opening a text: the backend cannot be asked for it. */
export const openedQuery = queryOptions<Opened | null>({
  queryKey: keys.opened,
  queryFn: () => null,
});

export function setupQuery(backend: Backend) {
  return queryOptions({
    queryKey: keys.setup,
    queryFn: async (context): Promise<Setup> => newest(context, await backend.setup()),
  });
}

export function playbackQuery(backend: Backend) {
  return queryOptions({
    queryKey: keys.playback,
    queryFn: async (context): Promise<Heard> => {
      const playback = await backend.playback();
      return newest(context, hear(undefined, playback, performance.now()));
    },
  });
}

/** Ask only when setup is ready: until then the backend has no voices to name. */
export function voicesQuery(backend: Backend) {
  return queryOptions({ queryKey: keys.voices, queryFn: () => backend.voices() });
}

export function voiceQuery(backend: Backend) {
  return queryOptions({ queryKey: keys.voice, queryFn: () => backend.voice() });
}
