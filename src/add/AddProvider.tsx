import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { QueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { createContext, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";

import { useBackend } from "../backend/context";
import { keys } from "../backend/live";
import { toProblem } from "../backend/problem";
import type { Backend, Entry, Library, Problem } from "../backend/types";
import { isNarrow } from "../desk/useNarrow";
import { useAnnounce } from "../ui/announcer";
import { nothingHasFocus } from "../ui/focus";
import { words } from "../words";

/** The three choices of the sheet. */
export const WAYS = ["file", "text", "link"] as const;
export type Way = (typeof WAYS)[number];

/** What is in the sheet's fields. It is kept when the sheet closes: typing it was work. */
export type Draft = {
  text: string;
  /** Null until somebody has given it a title: it is called by its first line. */
  title: string | null;
  link: string;
};

const EMPTY: Draft = { text: "", title: null, link: "" };

export type ToAdd =
  | { way: "file"; files: readonly File[] }
  | { way: "text"; text: string; title: string }
  | { way: "link"; url: string }
  | { way: "story" };

/** Something the backend would not take. */
export type Refusal = { names: readonly string[]; problem: Problem };

type AddSheetState = {
  /** The choice the sheet is open on, or null while it is closed. */
  way: Way | null;
  draft: Draft;
  /** Why the last thing was not added. It is said where the next try is made. */
  refusal: Refusal | null;
  busy: boolean;
  open: (what?: { way: Way } & Partial<Draft>) => void;
  close: () => void;
  change: (draft: Partial<Draft>) => void;
  add: (what: ToAdd) => void;
};

const AddContext = createContext<AddSheetState | null>(null);

export function useAddSheet(): AddSheetState {
  const state = useContext(AddContext);
  if (state === null) throw new Error("useAddSheet was called outside an AddProvider");
  return state;
}

/** Everything that adds to the library goes through here, whichever way it came in. */
export function AddProvider({ children }: { children: ReactNode }) {
  const backend = useBackend();
  const client = useQueryClient();
  const navigate = useNavigate();
  const announce = useAnnounce();
  const [way, setWay] = useState<Way | null>(null);
  const [draft, setDraft] = useState(EMPTY);
  const [refusal, setRefusal] = useState<Refusal | null>(null);

  // Back to where the keyboard was, when the sheet closes and nothing was added. When
  // something was, the page and the player show it, and say where the focus goes.
  const cameFrom = useRef<Element | null>(null);
  useEffect(() => {
    if (way !== null) return;
    if (cameFrom.current instanceof HTMLElement && nothingHasFocus()) cameFrom.current.focus();
    cameFrom.current = null;
  }, [way]);

  const { mutate, isPending } = useMutation({
    mutationFn: (what: ToAdd) => putIn(backend, what),
    onSuccess: ({ added, refusal: refused }, what) => {
      list(client, added);
      setRefusal(refused);
      if (added.length > 0) announce(words.library.announce.added(added.map(({ title }) => title)));
      if (refused !== null) {
        // The page that offers the story says it itself.
        if (what.way !== "story") setWay(what.way);
        return;
      }
      cameFrom.current = null;
      setWay(null);
      setDraft((before) => without(what, before));
      const [only, ...more] = added;
      // One thing is what somebody wants to hear now. Several are for the library.
      if (only !== undefined && more.length === 0) {
        void navigate({ to: "/read/$id", params: { id: only.id } });
      } else if (isNarrow()) {
        void navigate({ to: "/library" });
      }
    },
  });

  const state = useMemo<AddSheetState>(
    () => ({
      way,
      draft,
      refusal,
      busy: isPending,
      open: (what = { way: "file" }) => {
        const { way: opened, ...fields } = what;
        if (way === null) cameFrom.current = document.activeElement;
        setRefusal(null);
        setWay(opened);
        // A text that has just been pasted is called by its own first line, not the last one's.
        const title = fields.text === undefined ? {} : { title: null };
        setDraft((before) => ({ ...before, ...title, ...fields }));
      },
      close: () => {
        setWay(null);
        setRefusal(null);
      },
      change: (fields) => {
        setRefusal(null);
        setDraft((before) => ({ ...before, ...fields }));
      },
      add: (what) => {
        if (!isPending) mutate(what);
      },
    }),
    [way, draft, refusal, isPending, mutate],
  );
  return <AddContext value={state}>{children}</AddContext>;
}

type Outcome = { added: Entry[]; refusal: Refusal | null };

/**
 * What was added is in the list before its page is shown. The backend's own message with
 * the new library comes by another way than its answer, and may come after it: the page of
 * a document that is not in the library takes it for one that was removed.
 */
function list(client: QueryClient, added: readonly Entry[]): void {
  client.setQueryData<Library>(keys.library, (library) => {
    if (library === undefined) return library;
    const missing = added.filter(({ id }) => library.entries.every((entry) => entry.id !== id));
    if (missing.length === 0) return library;
    return { ...library, entries: [...library.entries, ...missing] };
  });
}

async function putIn(backend: Backend, what: ToAdd): Promise<Outcome> {
  switch (what.way) {
    case "file":
      return putFilesIn(backend, what.files);
    case "text":
      return put(what.title, () =>
        what.title.trim() === ""
          ? backend.addText(what.text)
          : backend.addText(what.text, what.title.trim()),
      );
    case "link":
      return put(what.url, () => backend.addLink(what.url));
    case "story":
      return put(words.add.story, () => backend.addStory());
  }
}

async function put(name: string, add: () => Promise<Entry>): Promise<Outcome> {
  try {
    return { added: [await add()], refusal: null };
  } catch (error) {
    return { added: [], refusal: { names: [name], problem: toProblem(error) } };
  }
}

/** One after the other, in the order they were given. One that is refused stops no other. */
async function putFilesIn(backend: Backend, files: readonly File[]): Promise<Outcome> {
  const outcomes: Outcome[] = [];
  for (const file of files) {
    outcomes.push(
      await put(file.name, async () =>
        backend.addFile(file.name, new Uint8Array(await file.arrayBuffer())),
      ),
    );
  }
  const refused = outcomes.flatMap((one) => one.refusal ?? []);
  const [first] = refused;
  return {
    added: outcomes.flatMap((one) => one.added),
    refusal:
      first === undefined
        ? null
        : { names: refused.flatMap(({ names }) => names), problem: first.problem },
  };
}

/** What was added is done with. What else was typed stays. */
function without(what: ToAdd, draft: Draft): Draft {
  if (what.way === "text") return { ...draft, text: "", title: null };
  if (what.way === "link") return { ...draft, link: "" };
  return draft;
}
