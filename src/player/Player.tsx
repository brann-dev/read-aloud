import { useSuspenseQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useRef } from "react";

import { useBackend } from "../backend/context";
import { currentSentence } from "../backend/heard";
import { playbackQuery, setupQuery } from "../backend/live";
import type { Document } from "../backend/types";
import { useAnnouncement } from "../ui/announcer";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import { announcement, controlFor } from "./control";
import { EndMatter } from "./EndMatter";
import { Foot } from "./Foot";
import { Header } from "./Header";
import type { KeyAction } from "./keys";
import styles from "./Player.module.css";
import { ReadingText } from "./ReadingText";
import { nextSize, useTextSize } from "./textSize";
import { useFollow } from "./useFollow";
import { usePlayerKeys } from "./usePlayerKeys";
import { useTransport } from "./useTransport";

export function Player({ document }: { document: Document }) {
  const backend = useBackend();
  const { data: setup } = useSuspenseQuery(setupQuery(backend));
  const { data: heard } = useSuspenseQuery(playbackQuery(backend));
  const navigate = useNavigate();
  const [size, setSize] = useTextSize();

  const text = useRef<HTMLElement>(null);
  const header = useRef<HTMLElement>(null);
  const foot = useRef<HTMLElement>(null);

  const { playback } = heard;
  const { chapter, sentences, title } = document;
  const control = controlFor(setup, heard);
  const follow = useFollow({ text, header, foot }, currentSentence(playback), size);
  const transport = useTransport({ chapter, sentences, playback, control, onJump: follow.expectJump });

  useWindowTitle(words.windowTitle(title));
  useAnnouncement(announcement(control, playback.state));
  usePlayerKeys((action: KeyAction) => {
    switch (action) {
      case "toggle":
        return transport.press();
      case "larger":
        return setSize(nextSize(size, 1));
      case "smaller":
        return setSize(nextSize(size, -1));
      case "leave":
        return void navigate({ to: "/paste" });
      default:
        return transport.go(action);
    }
  });

  const finished = playback.state === "finished";
  const started = playback.state !== "idle";
  return (
    <div className={styles.player}>
      <Header ref={header} title={title} />
      <main className={styles.page} data-finished={finished}>
        <ReadingText
          document={document}
          heard={heard}
          size={size}
          text={text}
          onPlay={transport.playFrom}
          onWord={follow.onWord}
        />
        {finished && <EndMatter onListenAgain={transport.press} />}
      </main>
      <Foot
        ref={foot}
        sentences={sentences}
        heard={heard}
        control={control}
        transport={transport}
        size={size}
        onSize={setSize}
        onGoBack={follow.away && started ? follow.goBack : null}
      />
    </div>
  );
}
