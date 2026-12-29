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

/** Reads `message` out whenever it becomes another one. Empty says nothing. */
export function useAnnouncement(message: string): void {
  const announce = useContext(AnnounceContext);
  useEffect(() => {
    announce(message);
    return () => announce("");
  }, [announce, message]);
}
