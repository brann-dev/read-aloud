import { useSuspenseQuery } from "@tanstack/react-query";
import { Navigate } from "@tanstack/react-router";

import { Ask } from "../add/Ask";
import { useBackend } from "../backend/context";
import { libraryQuery, readingQuery, setupQuery } from "../backend/live";
import { VoicesFailed } from "../first-run/VoicesFailed";
import { startingDocument } from "./start";
import { useNarrow } from "./useNarrow";

/**
 * What is beside the library when no document was chosen. In a narrow window that is
 * nothing, unless the library is empty: then the page asks for the first thing.
 */
export function LibraryPage() {
  const backend = useBackend();
  const { data: setup } = useSuspenseQuery(setupQuery(backend));
  const { data: library } = useSuspenseQuery(libraryQuery(backend));
  const { data: reading } = useSuspenseQuery(readingQuery(backend));
  const document = startingDocument(library, reading);
  // The window was made wider: there is room for the text again.
  if (!useNarrow() && document !== null) {
    return <Navigate to="/read/$id" params={{ id: document }} replace />;
  }
  if (setup.state === "failed" && library.entries.length === 0) return <VoicesFailed setup={setup} />;
  return <Ask />;
}
