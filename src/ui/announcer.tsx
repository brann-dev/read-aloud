import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";

/** Enough that none is gone before it has been read out. */
const KEPT = 4;

const AnnounceContext = createContext<(message: string) => void>(() => undefined);

/**
 * The one polite live region. It stays in the page while the screens change: a region that
 * comes with its message already in it is not read out. Messages are added to it, not put in
 * the place of the last: "Added: TITLE" and "Ready to play" come in the same moment, and
 * both are to be heard.
 */
export function Announcer({ children }: { children: ReactNode }) {
  const [messages, setMessages] = useState<{ id: number; text: string }[]>([]);
  const lastId = useRef(0);
  const announce = useCallback((text: string): void => {
    lastId.current += 1;
    const message = { id: lastId.current, text };
    setMessages((before) => [...before, message].slice(-KEPT));
  }, []);
  return (
    <AnnounceContext value={announce}>
      {children}
      <div className="for-screen-readers" role="status" aria-atomic="false">
        {messages.map(({ id, text }) => (
          <p key={id}>{text}</p>
        ))}
      </div>
    </AnnounceContext>
  );
}

/** For something that has happened, such as "Added: TITLE". */
export function useAnnounce(): (message: string) => void {
  return useContext(AnnounceContext);
}

/**
 * Reads `message` out whenever it becomes another one, or is about something else: `about`
 * tells apart two states that are said in the same words. Empty says nothing.
 */
export function useAnnouncement(message: string, about?: unknown): void {
  const announce = useAnnounce();
  useEffect(() => {
    if (message !== "") announce(message);
  }, [announce, message, about]);
}
