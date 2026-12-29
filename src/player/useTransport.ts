import { useEffect, useRef } from "react";

import { useSpeech, useStartSetup } from "../backend/actions";
import { currentSentence } from "../backend/heard";
import type { Playback, Sentence } from "../backend/types";
import type { Control } from "./control";
import { stepFrom } from "./steps";
import type { Step } from "./steps";

export type Transport = {
  /** Whether a step that way leads anywhere. */
  can: (step: Step) => boolean;
  go: (step: Step) => void;
  playFrom: (sentence: number) => void;
  /** What the large button does: play, pause or try again. */
  press: () => void;
};

type Props = {
  sentences: readonly Sentence[];
  playback: Playback;
  control: Control;
  /** Called before the voice goes to a place the person chose. */
  onJump: () => void;
};

export function useTransport({ sentences, playback, control, onJump }: Props): Transport {
  const { play, pause } = useSpeech();
  const startSetup = useStartSetup();
  const current = currentSentence(playback);
  const voicesReady = control.kind !== "waiting" && control.kind !== "retry-setup";

  // The sentence asked for, until the backend says it is there: three quick presses of
  // Forward go three sentences on, and not three times to the next one.
  const asked = useRef<number | null>(null);
  useEffect(() => {
    if (current === asked.current || playback.state === "failed") asked.current = null;
  }, [current, playback.state]);

  function target(step: Step): number | null {
    // After the end, one step back is the last sentence.
    const from = asked.current ?? current ?? sentences.length;
    const to = stepFrom(sentences, from, step);
    // In the first sentence, back says it again.
    const again = step === "back" || step === "back-paragraph" ? playback.state !== "idle" : false;
    return to ?? (again ? 0 : null);
  }

  function playFrom(sentence: number): void {
    if (!voicesReady) return;
    asked.current = sentence;
    onJump();
    play(sentence);
  }

  return {
    can: (step) => voicesReady && target(step) !== null,
    go: (step) => {
      const sentence = target(step);
      if (sentence !== null) playFrom(sentence);
    },
    playFrom,
    press: () => {
      switch (control.kind) {
        case "waiting":
          return;
        case "retry-setup":
          return startSetup();
        case "retry-play":
          return playFrom(control.sentence);
        case "pause":
        case "preparing":
          return pause();
        case "play":
          return playback.state === "paused" ? play() : playFrom(0);
      }
    },
  };
}
