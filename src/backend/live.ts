/**
 * What the backend owns, kept in the query cache: asked for once, and from then on replaced
 * by what the backend sends. Nothing asks again on a timer.
 */
import { QueryClient, queryOptions } from "@tanstack/react-query";
import type { QueryFunctionContext } from "@tanstack/react-query";

import { hear } from "./heard";
import type { Heard } from "./heard";
import type {
  Backend,
  Document,
  Library,
  OwnWord,
  OwnWords,
  PhoneDoor,
  Phones,
  Quality,
  QualityChooser,
  Reading,
  Saver,
  Saving,
  SavingPlan,
  Setup,
  SleepTimer,
  Unsubscribe,
  Updater,
  Updates,
} from "./types";

/** The document in the player, with the text it was made from. */
export type Opened = { text: string; document: Document };

export const keys = {
  setup: ["setup"],
  library: ["library"],
  reading: ["reading"],
  playback: ["playback"],
  voices: ["voices"],
  voice: ["voice"],
  opened: ["opened"],
  sleepTimer: ["sleep-timer"],
  phones: ["phones"],
  savings: ["savings"],
  savingPlan: ["saving-plan"],
  updates: ["updates"],
  quality: ["quality"],
  ownWords: ["own-words"],
  licences: ["licences"],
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
  const stopLibrary = backend.onLibrary((library) =>
    client.setQueryData<Library>(keys.library, library),
  );
  const stopReading = backend.onReading((reading) =>
    client.setQueryData<Reading | null>(keys.reading, reading),
  );
  const stopPlayback = backend.onPlayback((playback) => {
    const now = performance.now();
    client.setQueryData<Heard>(keys.playback, (before) => hear(before, playback, now));
  });
  const stopSleepTimer = backend.onSleepTimer((timer) =>
    client.setQueryData<SleepTimer>(keys.sleepTimer, timer),
  );
  const stopPhones = backend.phones?.onChange((phones) =>
    client.setQueryData<Phones>(keys.phones, phones),
  );
  const stopSavings = backend.saver?.onChange((savings) =>
    client.setQueryData<Saving[]>(keys.savings, savings),
  );
  const stopUpdates = backend.updates?.onChange((updates) =>
    client.setQueryData<Updates>(keys.updates, updates),
  );
  const stopQuality = backend.quality?.onChange((quality) => {
    const before = client.getQueryData<Quality>(keys.quality);
    client.setQueryData<Quality>(keys.quality, quality);
    // Another level can have other voices, and speak in another one of them.
    if (before !== undefined && before.using !== quality.using) {
      void client.invalidateQueries({ queryKey: keys.voices });
      void client.invalidateQueries({ queryKey: keys.voice });
    }
  });
  const stopOwnWords = backend.ownWords?.onChange((words) =>
    client.setQueryData<OwnWord[]>(keys.ownWords, words),
  );
  return () => {
    stopSetup();
    stopLibrary();
    stopReading();
    stopPlayback();
    stopSleepTimer();
    stopPhones?.();
    stopSavings?.();
    stopUpdates?.();
    stopQuality?.();
    stopOwnWords?.();
  };
}

/** A change that came while the question was under way is newer than its answer, and wins. */
function newest<State>({ client, queryKey }: QueryFunctionContext, answer: State): State {
  return client.getQueryData<State>(queryKey) ?? answer;
}

/** Only ever put there by opening a text: the backend cannot be asked for the text. */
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

export function libraryQuery(backend: Backend) {
  return queryOptions({
    queryKey: keys.library,
    queryFn: async (context): Promise<Library> => newest(context, await backend.library()),
  });
}

/** The document that is being read, or would be on Play. */
export function readingQuery(backend: Backend) {
  return queryOptions({
    queryKey: keys.reading,
    queryFn: async (context): Promise<Reading | null> => {
      const answer = await backend.reading();
      // Not `newest`: that nothing is being read any more is an answer too.
      const told = context.client.getQueryData<Reading | null>(context.queryKey);
      return told === undefined ? answer : told;
    },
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

export function sleepTimerQuery(backend: Backend) {
  return queryOptions({
    queryKey: keys.sleepTimer,
    queryFn: async (context): Promise<SleepTimer> => newest(context, await backend.sleepTimer()),
  });
}

export function phonesQuery(door: PhoneDoor) {
  return queryOptions({
    queryKey: keys.phones,
    queryFn: async (context): Promise<Phones> => newest(context, await door.state()),
  });
}

/** Without a saver, on a phone, there is nothing under way. */
export function savingsQuery(saver: Saver | null) {
  return queryOptions({
    queryKey: keys.savings,
    queryFn: async (context): Promise<Saving[]> => newest(context, (await saver?.state()) ?? []),
  });
}

/** It is asked for anew each time somebody wants to see it: what is on the disk can have changed. */
export function savingPlanQuery(saver: Saver, id: number) {
  return queryOptions({
    queryKey: [...keys.savingPlan, id],
    queryFn: (): Promise<SavingPlan> => saver.plan(id),
    staleTime: 0,
    gcTime: 0,
  });
}

export function updatesQuery(updater: Updater) {
  return queryOptions({
    queryKey: keys.updates,
    queryFn: async (context): Promise<Updates> => newest(context, await updater.state()),
  });
}

/** Without a chooser, on a phone, there is nothing to choose. */
export function qualityQuery(chooser: QualityChooser | null) {
  return queryOptions({
    queryKey: keys.quality,
    queryFn: async (context): Promise<Quality | null> =>
      chooser === null ? null : newest(context, await chooser.state()),
  });
}

export function ownWordsQuery(ownWords: OwnWords) {
  return queryOptions({
    queryKey: keys.ownWords,
    queryFn: async (context): Promise<OwnWord[]> => newest(context, await ownWords.state()),
  });
}

export function licencesQuery(backend: Backend) {
  return queryOptions({ queryKey: keys.licences, queryFn: () => backend.licences() });
}

export function voicesQuery(backend: Backend) {
  return queryOptions({ queryKey: keys.voices, queryFn: () => backend.voices() });
}

export function voiceQuery(backend: Backend) {
  return queryOptions({ queryKey: keys.voice, queryFn: () => backend.voice() });
}
