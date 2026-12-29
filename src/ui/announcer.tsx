import { createContext, useContext, useEffect, useState } from "react";
import type { ReactNode } from "react";

const AnnounceContext = createContext<(message: string) => void>(() => undefined);

/**
 * The one polite live region. It stays in the page while the screens change: a region that
 * comes with its message already in it is not read out.
 */
export function Announcer({ children }: { children: ReactNode }) {
  const [message, setMessage] = useState("");
  return (
    <AnnounceContext value={setMessage}>
      {children}
      <p className="for-screen-readers" role="status">
        {message}
      </p>
    </AnnounceContext>
  );
}

/** For something that has happened, such as "Added: TITLE". */
export function useAnnounce(): (message: string) => void {
  return useContext(AnnounceContext);
}

/**
 * Reads `message` out whenever it becomes another one, or is about something else: `about`
 * tells apart two states that are said in the same words. Empty says nothing, and leaves
 * what somebody else has just said.
 */
export function useAnnouncement(message: string, about?: unknown): void {
  const announce = useAnnounce();
  useEffect(() => {
    if (message !== "") announce(message);
  }, [announce, message, about]);
}
