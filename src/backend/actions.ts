/** What the screens ask the backend to do. A refusal becomes a state the screens can show. */
import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { QueryClient } from "@tanstack/react-query";

import { documentKey } from "./documents";
import { ask, currentSentence, hear } from "./heard";
import type { Heard } from "./heard";
import { useBackend } from "./context";
import { keys } from "./live";
import { toProblem } from "./problem";
import type { Backend, Document, Place, Playback, Reading, Setup } from "./types";

/** Starts the download, or carries it on after a failure. */
export function useStartSetup(): () => void {
  const backend = useBackend();
  const client = useQueryClient();
  const { mutate } = useMutation({
    mutationFn: () => backend.startSetup(),
    onError: (error) => {
      client.setQueryData<Setup>(keys.setup, (setup) => {
        if (setup === undefined || setup.state === "ready") return setup;
        const doneBytes = setup.state === "needed" ? 0 : setup.doneBytes;
        return { state: "failed", problem: toProblem(error), doneBytes, totalBytes: setup.totalBytes };
      });
    },
  });
  return () => {
    // At once, not when the first message comes: "needed" is what brings up the welcome
    // page, and the person has just left it.
    client.setQueryData<Setup>(keys.setup, (setup) => {
      if (setup === undefined || setup.state === "ready") return setup;
      const doneBytes = setup.state === "needed" ? 0 : setup.doneBytes;
      return { state: "downloading", doneBytes, totalBytes: setup.totalBytes };
    });
    mutate();
  };
}

/** Whether the voice is speaking, or about to. */
export function isSounding({ state }: Playback): boolean {
  return state === "playing" || state === "preparing";
}

/** Makes this the document that is read. Whatever was playing stops. */
async function openDocument(
  backend: Backend,
  client: QueryClient,
  id: number,
): Promise<Document> {
  const document = await backend.open(id);
  const { title, chapter, sentence } = document;
  client.setQueryData<Document>(documentKey(id, chapter), document);
  // The messages that say all this may still be on their way, and the player must not show
  // a place in the last document.
  client.setQueryData<Reading | null>(keys.reading, { id, title, chapter });
  const idle = { state: "idle", chapter, sentence } as const;
  client.setQueryData<Heard>(keys.playback, hear(undefined, idle, performance.now()));
  return document;
}

/**
 * What is chosen to be looked at also becomes what is read, so that Play plays what is on
 * the screen. Unless something is being listened to: that is not taken away by looking.
 */
export async function openIfSilent(
  backend: Backend,
  client: QueryClient,
  id: number,
): Promise<void> {
  const reading = client.getQueryData<Reading | null>(keys.reading) ?? null;
  const heard = client.getQueryData<Heard>(keys.playback);
  if (reading?.id === id) return;
  if (reading !== null && heard !== undefined && isSounding(heard.playback)) return;
  await openDocument(backend, client, id);
}

export type Speech = {
  /** From `place`, or from where it was paused. */
  play: (place?: Place) => void;
  pause: () => void;
  /** The place the voice is at, or was asked to go to. Null when it is at the end. */
  place: () => Place | null;
};

export function useSpeech(): Speech {
  const backend = useBackend();
  const client = useQueryClient();
  const play = useMutation({
    mutationFn: (place: Place | undefined) => backend.play(place),
    onError: (error, place) => speechFailed(client, error, place),
  });
  const pause = useMutation({
    mutationFn: () => backend.pause(),
    onError: (error) => speechFailed(client, error, undefined),
  });
  return {
    play: (place) => {
      if (place !== undefined) {
        client.setQueryData<Heard>(keys.playback, (before) => before && ask(before, place));
      }
      play.mutate(place);
    },
    pause: () => pause.mutate(),
    // From the cache and not from the last drawing of the page: two presses can come between
    // one drawing and the next.
    place: () => {
      const heard = client.getQueryData<Heard>(keys.playback);
      if (heard === undefined) return null;
      if (heard.asked !== null) return heard.asked;
      const sentence = currentSentence(heard.playback);
      return sentence === null ? null : { chapter: heard.chapter, sentence };
    },
  };
}

export type Listen = {
  /** Reads `id` from `place`, or from where the listener was in it. */
  to: (id: number, place?: Place) => void;
  /** Why the last document could not be opened. */
  error: Error | null;
};

/** Listening to a document, whether or not it is the one that is being read. */
export function useListen(): Listen {
  const backend = useBackend();
  const client = useQueryClient();
  const speech = useSpeech();
  const open = useMutation({
    mutationFn: ({ id }: { id: number; place: Place | undefined }) =>
      openDocument(backend, client, id),
    onSuccess: (_document, { place }) => playIfAble(place),
  });

  /** Before the voices are here a document can be opened, and that is all. */
  function playIfAble(place: Place | undefined): void {
    if (client.getQueryData<Setup>(keys.setup)?.state === "ready") speech.play(place);
  }

  return {
    to: (id, place) => {
      if (client.getQueryData<Reading | null>(keys.reading)?.id === id) playIfAble(place);
      else open.mutate({ id, place });
    },
    error: open.error,
  };
}

function speechFailed(client: QueryClient, error: unknown, asked: Place | undefined): void {
  client.setQueryData<Heard>(keys.playback, (before) => {
    const sentence = asked?.sentence ?? (before && currentSentence(before.playback)) ?? 0;
    const chapter = asked?.chapter ?? before?.chapter ?? 0;
    const problem = toProblem(error);
    return hear(before, { state: "failed", chapter, sentence, problem }, performance.now());
  });
}

/**
 * Reads on from where the voice stood (from the beginning, after the end) unless it is
 * reading already. For a voice that has just been chosen: the way to hear it is to hear it.
 */
export function speakIfSilent(backend: Backend, client: QueryClient): void {
  // With no document there is nothing to say in the new voice, and before the voices are
  // here nothing to say it with.
  if (client.getQueryData<Setup>(keys.setup)?.state !== "ready") return;
  if ((client.getQueryData<Reading | null>(keys.reading) ?? null) === null) return;
  const state = client.getQueryData<Heard>(keys.playback)?.playback.state;
  if (state !== "idle" && state !== "paused" && state !== "finished") return;
  backend.play().catch((error: unknown) => speechFailed(client, error, undefined));
}

/** Shows the choice at once. If the backend objects, asks it which voice is in use now. */
export function useSetVoice() {
  const backend = useBackend();
  const client = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => backend.setVoice(id),
    onMutate: (id) => {
      client.setQueryData<string>(keys.voice, id);
    },
    // Not simply back to the one before: a voice that is in use but could not be written
    // down for the next start is an error too.
    onError: () => client.invalidateQueries({ queryKey: keys.voice }),
  });
}

/** Changes to one entry of the library. What it looks like afterwards comes from the backend. */
export function useEntryActions() {
  const backend = useBackend();
  const client = useQueryClient();
  const rename = useMutation({
    mutationFn: ({ id, title }: { id: number; title: string }) => backend.rename(id, title),
  });
  const remove = useMutation({
    mutationFn: (id: number) => backend.remove(id),
    // Its number may be given to something else later.
    onSuccess: (_nothing, id) => client.removeQueries({ queryKey: documentKey(id) }),
  });
  const retry = useMutation({ mutationFn: (id: number) => backend.retry(id) });
  return { rename, remove, retry };
}
