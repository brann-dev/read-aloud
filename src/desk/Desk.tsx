import { useSuspenseQuery } from "@tanstack/react-query";
import { Outlet, useLocation, useNavigate, useParams } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import { AddProvider, useAddSheet } from "../add/AddProvider";
import { AddSheet } from "../add/AddSheet";
import { DropToAdd } from "../add/DropToAdd";
import { useDropFiles } from "../add/useDropFiles";
import { usePasteAnywhere } from "../add/usePasteAnywhere";
import { useBackend } from "../backend/context";
import { libraryQuery } from "../backend/live";
import { useHearOfSamples } from "../backend/samples";
import { nextSpeed, useSetSpeed, useSpeed } from "../backend/speed";
import { isFirstRun } from "../first-run/steps";
import { Library } from "../library/Library";
import { Bar } from "../player/Bar";
import type { KeyAction } from "../player/keys";
import { useNowReading } from "../player/useNowReading";
import { usePlayerKeys } from "../player/usePlayerKeys";
import { useTransport } from "../player/useTransport";
import { nextSize, textSize } from "../settings/textSize";
import { useAnnounce } from "../ui/announcer";
import { nothingHasFocus } from "../ui/focus";
import { words } from "../words";
import styles from "./Desk.module.css";
import { isNarrow } from "./useNarrow";
import { createVoiceCalls, VoiceCallsProvider } from "./voiceCalls";

/** The window: the library, the page beside it, and the player under both. */
export function Desk() {
  const [calls] = useState(createVoiceCalls);
  return (
    <VoiceCallsProvider value={calls}>
      <AddProvider>
        <Regions />
      </AddProvider>
    </VoiceCallsProvider>
  );
}

function Regions() {
  const { data: library } = useSuspenseQuery(libraryQuery(useBackend()));
  const path = useLocation({ select: ({ pathname }) => pathname });
  const shown = useParams({ strict: false, select: ({ id }) => id ?? null });
  const navigate = useNavigate();
  const now = useNowReading();
  const transport = useTransport(now);
  const speed = useSpeed();
  const setSpeed = useSetSpeed();
  const announce = useAnnounce();
  useHearOfSamples();
  const { way, open, close, add } = useAddSheet();
  const column = useRef<HTMLElement>(null);

  const welcoming = path === "/welcome";
  const held = useDropFiles(!welcoming, (files) => add({ way: "file", files }));
  usePasteAnywhere(!welcoming && way === null, open);

  // The sheet lies over a page. When that page goes, so does the sheet.
  useEffect(close, [path]);

  // In a narrow window one of the two shows at a time. With an empty library that is the
  // page, which asks for something to put in it.
  const pane = path === "/library" && library.entries.length > 0 ? "library" : "page";
  function goToColumn(): void {
    const { current } = column;
    const target =
      current?.querySelector<HTMLElement>("[aria-current]") ??
      current?.querySelector<HTMLElement>("a, button");
    target?.focus();
  }
  useEffect(() => {
    if (pane === "library" && nothingHasFocus()) goToColumn();
  }, [pane]);

  function changeSpeed(by: 1 | -1): void {
    const next = nextSpeed(speed, by);
    if (next !== speed) setSpeed.mutate(next);
    // Also at either end, where nothing else says that the key was heard.
    announce(words.player.announce.speed(next));
  }

  usePlayerKeys((action: KeyAction) => {
    switch (action) {
      case "toggle":
        return transport.press();
      case "faster":
        return changeSpeed(1);
      case "slower":
        return changeSpeed(-1);
      case "larger":
        return textSize.write(nextSize(textSize.read(), 1));
      case "smaller":
        return textSize.write(nextSize(textSize.read(), -1));
      case "leave":
        if (isNarrow() && path !== "/licences") return void navigate({ to: "/library" });
        if (path === "/settings" || path === "/phones") return void navigate({ to: "/" });
        if (path === "/licences") return void navigate({ to: "/settings" });
        // The library is on the screen already: the keyboard goes there.
        return goToColumn();
      default:
        return transport.go(action);
    }
  });

  return (
    <div className={styles.desk} data-pane={pane} data-sheet={way !== null} data-held={held}>
      <Library
        ref={column}
        now={now}
        shown={shown}
        asking={path !== "/settings" && path !== "/licences" && path !== "/phones"}
        settings={!isFirstRun(path)}
      />
      <div className={styles.page} inert={way !== null}>
        <Outlet />
      </div>
      {way !== null && <AddSheet way={way} />}
      <Bar
        now={now}
        transport={transport}
        onScreen={shown !== null && shown === now?.reading.id}
        // The page itself says that the voices did not come, when it has nothing else to show.
        saidAbove={path === "/library" && library.entries.length === 0}
      />
      {held && <DropToAdd />}
    </div>
  );
}
