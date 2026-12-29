/** What the screens ask the backend to do. A refusal becomes a state the screens can show. */
import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { QueryClient } from "@tanstack/react-query";

import { ask, currentSentence, hear } from "./heard";
import type { Heard } from "./heard";
import { useBackend } from "./context";
import { keys } from "./live";
import type { Opened } from "./live";
import { toProblem } from "./problem";
import type { Backend, Document, Place, Setup } from "./types";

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

/**
 * Puts a text in the library and makes it the document in the player. Listening to the text
 * that is still in the box once more opens the one that was added for it.
 */
export function useOpen() {
  const backend = useBackend();
  const client = useQueryClient();
  return useMutation({
    mutationFn: async (text: string): Promise<Document> => {
      const before = client.getQueryData<Opened | null>(keys.opened) ?? null;
      const added = before?.text === text ? before.document : await backend.addText(text);
      return backend.open(added.id);
    },
    onSuccess: (document, text) => {
      client.setQueryData<Opened>(keys.opened, { text, document });
      // Opening stops what was playing. The message that says so may still be on its way,
      // and the player must not open on a place in the last document.
      const { chapter, sentence } = document;
      const idle = { state: "idle", chapter, sentence } as const;
      client.setQueryData<Heard>(keys.playback, hear(undefined, idle, performance.now()));
    },
  });
}

export type Speech = {
  /** From `place`, or from where it was paused. */
  play: (place?: Place) => void;
  pause: () => void;
  /** The sentence the voice is at, or was asked to go to. Null when it is at the end. */
  sentence: () => number | null;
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
    sentence: () => {
      const heard = client.getQueryData<Heard>(keys.playback);
      return heard === undefined ? null : (heard.asked?.sentence ?? currentSentence(heard.playback));
    },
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

/** Stops the voice if it is speaking or about to. For leaving the player, by whatever way. */
export function stopSpeaking(backend: Backend, client: QueryClient): void {
  const state = client.getQueryData<Heard>(keys.playback)?.playback.state;
  if (state !== "playing" && state !== "preparing") return;
  backend.pause().catch((error: unknown) => speechFailed(client, error, undefined));
}

/**
 * Reads on from where the voice stood (from the beginning, after the end) unless it is
 * reading already. For a voice that has just been chosen: the way to hear it is to hear it.
 */
export function speakIfSilent(backend: Backend, client: QueryClient): void {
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
