/**
 * What the player and the text beside it ask of each other. They are two regions of the
 * window, and each decides by itself what it shows; this is how the text hears that somebody
 * wants to be where the voice is.
 */
import { createContext, useContext, useEffect, useEffectEvent } from "react";

export type VoiceCall =
  /** The voice is about to go to a place the person chose. */
  | "jump"
  /** The person wants to see where the voice is. */
  | "show"
  /** What the keyboard was on goes away: it belongs on the button that plays. */
  | "focus";

type Listener = (call: VoiceCall) => void;

export type VoiceCalls = {
  tell: (call: VoiceCall) => void;
  listen: (listener: Listener) => () => void;
};

export function createVoiceCalls(): VoiceCalls {
  const listeners = new Set<Listener>();
  return {
    tell: (call) => {
      for (const listener of listeners) listener(call);
    },
    listen: (listener) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}

const VoiceCallsContext = createContext<VoiceCalls>(createVoiceCalls());

export const VoiceCallsProvider = VoiceCallsContext.Provider;

export function useVoiceCalls(): VoiceCalls {
  return useContext(VoiceCallsContext);
}

export function useOnVoiceCall(answer: Listener): void {
  const calls = useVoiceCalls();
  const heard = useEffectEvent(answer);
  useEffect(() => calls.listen((call) => heard(call)), [calls]);
}
