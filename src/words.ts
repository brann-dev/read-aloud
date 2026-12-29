/**
 * Every word a person sees or hears from a screen reader, in one place, so that the app can
 * be translated. A phrase with a number in it is a function: word order differs between
 * languages.
 *
 * The app never says "model", "inference" or "GPU"; `docs/ux/flows.md` has the rules.
 */
import type { Problem, Voice } from "./backend/types";
import { splitDuration } from "./duration";

const megabytes = (bytes: number): number => Math.round(bytes / 1_000_000);
const twoDigits = (value: number): string => String(value).padStart(2, "0");

const voiceKinds: Record<Voice["accent"], Record<Voice["speaker"], string>> = {
  american: { woman: "American woman", man: "American man" },
  british: { woman: "British woman", man: "British man" },
};

export const words = {
  appName: "Read Aloud",
  windowTitle: (title: string) => `${title} · Read Aloud`,
  tryAgain: "Try again",
  details: "Details",
  close: "Close",

  welcome: {
    /** The first word carries the mark the player uses, so it is seen once before it is needed. */
    lineMarked: "Listen",
    lineRest: " to anything you’d rather not read.",
    promise: "Everything stays on this computer.",
    start: "Get started",
    firstStep: (totalBytes: number) =>
      `Sets up the voices first: ${megabytes(totalBytes)} MB, about a minute.`,
  },

  setup: {
    progress: (doneBytes: number, totalBytes: number) =>
      `Getting the voices ready: ${megabytes(doneBytes)} of ${megabytes(totalBytes)} MB`,
    /** With everything downloaded the voices are only being opened: no figures then. */
    almostReady: (doneBytes: number, totalBytes: number) =>
      doneBytes < totalBytes
        ? `Almost ready: ${megabytes(doneBytes)} of ${megabytes(totalBytes)} MB`
        : "Almost ready…",
    done: "The voices are ready.",
    notYet: "The voices are not here yet.",
  },

  paste: {
    title: "What would you like to hear?",
    text: "Text",
    listen: "Listen",
    noWords: "There are no words in this to read.",
  },

  player: {
    controls: "Player",
    text: "The text",
    newText: "New text",
    length: (ms: number): string => {
      // Seconds are rounded up as "left" is, so that the two agree before the voice starts.
      const whole = Math.ceil(ms / 1000) * 1000;
      const { hours, minutes, seconds } = splitDuration(whole);
      if (hours > 0) return `${hours} h ${minutes} min`;
      if (minutes > 0) return `${Math.round(whole / 60_000)} min`;
      return `${seconds} sec`;
    },
    timeSoFar: (ms: number): string => {
      const { hours, minutes, seconds } = splitDuration(ms);
      return hours > 0
        ? `${hours}:${twoDigits(minutes)}:${twoDigits(seconds)}`
        : `${minutes}:${twoDigits(seconds)}`;
    },
    timeLeft: (ms: number): string => {
      // Rounded up, so that it says "1 sec left" and not "0 sec left" while the voice speaks.
      const { hours, minutes, seconds } = splitDuration(Math.ceil(ms / 1000) * 1000);
      if (hours > 0) return `${hours} h ${minutes} min left`;
      if (minutes > 0 && seconds === 0) return `${minutes} min left`;
      if (minutes > 0) return `${minutes} min ${twoDigits(seconds)} left`;
      return `${seconds} sec left`;
    },
    play: "Play",
    pause: "Pause",
    back: "Back a sentence",
    forward: "Forward a sentence",
    backToReading: "Back to where it’s reading",
    gettingReady: "Getting ready…",
    catchingUp: "Catching up…",
    theEnd: "That’s the end.",
    listenAgain: "Listen again",

    voice: "Voice",
    voiceHint: "Choose one to hear it.",
    voiceKind: ({ accent, speaker }: Voice): string => voiceKinds[accent][speaker],

    textSize: "Text size",
    textSizes: { small: "Small", medium: "Medium", large: "Large", largest: "Extra large" },

    announce: {
      ready: "Ready to play",
      playing: "Playing",
      paused: "Paused",
    },
  },

  /** What went wrong and what to do next. `totalBytes` is how much the voices need, if known. */
  problem: (kind: Problem["kind"], totalBytes: number | null): string => {
    switch (kind) {
      case "offline":
      case "interrupted":
        return "The voices could not be downloaded. Check the internet connection.";
      case "no-space":
        return totalBytes === null
          ? "There isn’t enough free space for the voices."
          : `There isn’t enough free space for the voices (${megabytes(totalBytes)} MB needed).`;
      case "damaged":
        return "The voices arrived damaged twice. Try again later.";
      case "no-speakers":
        return "No speakers or headphones were found.";
      case "library-newer":
        return "Your library was made by a newer version of Read Aloud. Install that version to see it.";
      case "library-damaged":
        return "Your library was damaged. It was put aside, and a new one was started.";
      case "unknown-file":
        return "This kind of file can’t be opened here. PDF, EPUB, Word, Markdown and text files can.";
      case "copy-protected":
        return "This book is copy-protected by the shop it came from, so it can’t be opened here.";
      case "password":
        return "This file asks for a password, so it can’t be opened here. Save a copy without one, and add that.";
      case "too-large":
        return "This is too large to be opened here. Add a smaller part of it, or copy the text and paste it instead.";
      case "pictures-only":
        return "This PDF is made of pictures of pages. Reading those isn’t possible yet.";
      case "no-article":
        return "No article was found on that page. You can copy the text there and paste it instead.";
      case "page-unreachable":
        return "That page couldn’t be reached. Check the link and that this computer is online.";
      case "no-words":
        return "There are no words in this to read.";
      case "other":
        return "Something went wrong.";
    }
  },
} as const;
