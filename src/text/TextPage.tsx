import { useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { Navigate } from "@tanstack/react-router";
import { useEffect, useState } from "react";

import { openIfSilent } from "../backend/actions";
import { useBackend } from "../backend/context";
import { libraryQuery } from "../backend/live";
import { NotRead } from "./NotRead";
import { OpenText } from "./OpenText";
import { ReadingIn } from "./ReadingIn";

/**
 * The document that is being looked at. Give it the id as its key too: what was seen and
 * chosen in one document says nothing about the next.
 */
export function TextPage({ id }: { id: number }) {
  const backend = useBackend();
  const client = useQueryClient();
  const { data: library } = useSuspenseQuery(libraryQuery(backend));
  const entry = library.entries.find((one) => one.id === id);
  const state = entry?.state;

  // When it is chosen, and when it has been read in while somebody waited for it. Not when
  // the voice stops: a pause must not put another document into the player.
  const [offered, setOffered] = useState(false);
  useEffect(() => {
    if (state !== "ready") return;
    // Refused or not, from here on the page offers to listen to whatever is not being read.
    void openIfSilent(backend, client, id)
      .catch(() => undefined)
      .then(() => setOffered(true));
  }, [backend, client, id, state]);

  // It was removed, or the address is an old one.
  if (entry === undefined) return <Navigate to="/" replace />;
  switch (entry.state) {
    case "reading":
      return <ReadingIn entry={entry} />;
    case "failed":
      return <NotRead entry={entry} />;
    case "ready":
      return <OpenText entry={entry} offered={offered} />;
  }
}
