/** What the screens ask the backend to do. A refusal becomes a state the screens can show. */
import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { QueryClient } from "@tanstack/react-query";

import { currentSentence, hear } from "./heard";
import type { Heard } from "./heard";
import { useBackend } from "./context";
import { keys } from "./live";
import type { Opened } from "./live";
import { toProblem } from "./problem";
import type { Backend, Document, Setup } from "./types";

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

/** Makes a text the document in the player. */
export function useOpen() {
  const backend = useBackend();
  const client = useQueryClient();
  return useMutation({
    mutationFn: (text: string): Promise<Document> => backend.open(text),
    onSuccess: (document, text) => {
      client.setQueryData<Opened>(keys.opened, { text, document });
      // Opening stops what was playing. The message that says so may still be on its way,
      // and the player must not open on a place in the last document.
      client.setQueryData<Heard>(keys.playback, hear(undefined, { state: "idle" }, performance.now()));
    },
  });
}

export type Speech = {
  /** From `sentence`, or from where it was paused. */
  play: (sentence?: number) => void;
  pause: () => void;
};

export function useSpeech(): Speech {
  const backend = useBackend();
  const client = useQueryClient();
  const play = useMutation({
    mutationFn: (sentence: number | undefined) => backend.play(sentence),
    onError: (error, sentence) => speechFailed(client, error, sentence),
  });
  const pause = useMutation({
    mutationFn: () => backend.pause(),
    onError: (error) => speechFailed(client, error, undefined),
  });
  return { play: (sentence) => play.mutate(sentence), pause: () => pause.mutate() };
}

function speechFailed(client: QueryClient, error: unknown, asked: number | undefined): void {
  client.setQueryData<Heard>(keys.playback, (before) => {
    const here = before === undefined ? null : currentSentence(before.playback);
    const sentence = asked ?? here ?? 0;
    return hear(before, { state: "failed", sentence, problem: toProblem(error) }, performance.now());
  });
}

/** Stops the voice if it is speaking or about to. For leaving the player, by whatever way. */
export function stopSpeaking(backend: Backend, client: QueryClient): void {
  const state = client.getQueryData<Heard>(keys.playback)?.playback.state;
  if (state !== "playing" && state !== "preparing") return;
  backend.pause().catch((error: unknown) => speechFailed(client, error, undefined));
}

/** Shows the choice at once, and goes back to the voice in use if the backend refuses it. */
export function useSetVoice() {
  const backend = useBackend();
  const client = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => backend.setVoice(id),
    onMutate: (id) => {
      const before = client.getQueryData<string>(keys.voice);
      client.setQueryData<string>(keys.voice, id);
      return { before };
    },
    onError: (_error, _id, context) => {
      client.setQueryData<string>(keys.voice, context?.before);
    },
  });
}
