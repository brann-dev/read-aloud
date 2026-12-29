import { useQueryClient } from "@tanstack/react-query";

import { useSpeech, useStartSetup } from "../backend/actions";
import { useBackend } from "../backend/context";
import { documentQuery } from "../backend/documents";
import { useSpeed } from "../backend/speed";
import type { Document, Place } from "../backend/types";
import { useVoiceCalls } from "../desk/voiceCalls";
import { voicesReady } from "./control";
import { stepFrom } from "./steps";
import type { Step } from "./steps";
import { chapterAt, chapterStart, sentenceAt, timeline } from "./timeline";
import type { NowReading } from "./useNowReading";

/** The steps between places. The first and the last sentence are for moving in the text. */
export type VoiceStep = Exclude<Step, "first" | "last">;

export type Transport = {
  /** Whether a step that way leads anywhere. */
  can: (step: VoiceStep) => boolean;
  go: (step: VoiceStep) => void;
  /** To a time in the whole document. */
  seek: (ms: number) => void;
  /** What the large button does: play, pause or try again. */
  press: () => void;
};

/** Moves the voice about in the document that is being read. */
export function useTransport(now: NowReading | null): Transport {
  const backend = useBackend();
  const client = useQueryClient();
  const speech = useSpeech();
  const startSetup = useStartSetup();
  const calls = useVoiceCalls();
  const speed = useSpeed();
  const able = now !== null && voicesReady(now.control);

  function playFrom(place: Place): void {
    calls.tell("jump");
    speech.play(place);
  }

  /**
   * Does something with a chapter: at once if its text is here, so that three quick presses
   * of Skip go three sentences on, and otherwise when it has come.
   */
  function withChapter(chapter: number, act: (document: Document) => void): void {
    if (now === null) return;
    const query = documentQuery(backend, now.reading.id, chapter);
    const here = client.getQueryData(query.queryKey);
    // A chapter that cannot be fetched leaves the voice where it is.
    if (here === undefined) void client.fetchQuery(query).then(act, () => undefined);
    else act(here);
  }

  function step({ chapter, chapters, sentences }: Document, from: number | null, by: VoiceStep): void {
    // After the end, one step back is the last sentence.
    const to = stepFrom(sentences, from ?? sentences.length, by);
    if (to !== null) return playFrom({ chapter, sentence: to });
    if (by === "forward" || by === "forward-paragraph") {
      if (from !== null && chapter + 1 < chapters.length) playFrom({ chapter: chapter + 1, sentence: 0 });
      return;
    }
    // In the first sentence of all, back says it again.
    if (chapter === 0) return playFrom({ chapter, sentence: 0 });
    withChapter(chapter - 1, (before) => {
      const last = stepFrom(before.sentences, before.sentences.length, by);
      playFrom({ chapter: chapter - 1, sentence: last ?? 0 });
    });
  }

  return {
    can: (by) => {
      if (!able || now.chapter === null) return false;
      const { chapter, chapters, sentences } = now.chapter.document;
      const from = speech.place();
      if (by === "back" || by === "back-paragraph") {
        const atStart = from !== null && from.chapter === 0 && from.sentence === 0;
        return !atStart || now.heard.playback.state !== "idle";
      }
      if (from === null) return false;
      return chapter + 1 < chapters.length || stepFrom(sentences, from.sentence, by) !== null;
    },
    go: (by) => {
      if (!able) return;
      const from = speech.place();
      if (from === null) return withChapter(now.heard.chapter, (last) => step(last, null, by));
      const nowhere = from.chapter === 0 && from.sentence === 0 && now.heard.playback.state === "idle";
      if (nowhere && (by === "back" || by === "back-paragraph")) return;
      withChapter(from.chapter, (here) => step(here, from.sentence, by));
    },
    seek: (ms) => {
      if (!able || now.chapter === null) return;
      const { document, line } = now.chapter;
      const chapter = chapterAt(line, ms);
      if (chapter === document.chapter) return playFrom({ chapter, sentence: sentenceAt(line, ms) });
      withChapter(chapter, (there) => {
        // Only the voice's chapter has real lengths, so the time is counted from the
        // chapter's own start.
        const guessed = timeline(there, new Map(), speed);
        const into = ms - chapterStart(line, chapter);
        const sentence = sentenceAt(guessed, chapterStart(guessed, chapter) + into);
        playFrom({ chapter, sentence });
      });
    },
    press: () => {
      if (now === null) return;
      const { control, heard } = now;
      switch (control.kind) {
        case "waiting":
          return;
        case "retry-setup":
          return startSetup();
        case "retry-play":
          return playFrom({ chapter: heard.chapter, sentence: control.sentence });
        case "pause":
        case "preparing":
          return speech.pause();
        case "again":
          return playFrom({ chapter: 0, sentence: 0 });
        case "play": {
          const { playback } = heard;
          if (playback.state !== "idle") return speech.play();
          return playFrom({ chapter: playback.chapter, sentence: playback.sentence });
        }
      }
    },
  };
}
