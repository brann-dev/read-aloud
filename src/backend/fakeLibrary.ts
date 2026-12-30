/** The library of the made-up backend: kept in memory, and read in after a moment. */
import { deskShelf } from "./fakeDesk";
import type { DeskState } from "./fakeDesk";
import { observable } from "./observable";
import { splitText, titleOf } from "./fakeText";
import type { Document, Entry, Library, Place, Problem, Progress, Sentence } from "./types";

/** Why a file or a link fails to be read in, as `?fake=` names it. */
export const READING_FAILURES = {
  "unknown-file": "unknown-file",
  "copy-protected": "copy-protected",
  password: "password",
  "too-large": "too-large",
  "pictures-only": "pictures-only",
  "no-article": "no-article",
  "page-unreachable": "page-unreachable",
  "no-words": "no-words",
  unreadable: "other",
} as const satisfies Record<string, Problem["kind"]>;

type FailureKind = (typeof READING_FAILURES)[keyof typeof READING_FAILURES];

export type LibraryOptions = {
  /** There is something of every sort in it from the start. */
  filled: boolean;
  /** The library of the wireframes is in it from the start. */
  desk: DeskState | null;
  slow: boolean;
  readingFails: FailureKind | null;
};

type Chapter = {
  title: string | null;
  sentences: Sentence[];
  /** The paragraphs that are headings, if there are any. */
  headings?: number[];
};

/** An entry without what follows from its chapters and its place. */
export type Kept = Pick<Entry, "id" | "title" | "kind" | "source" | "author" | "addedAt"> & {
  chapters: Chapter[];
  state: "reading" | "ready" | Problem;
  place: Place | null;
  finished: boolean;
  opened: boolean;
};

const KINDS: Record<string, Entry["kind"]> = {
  pdf: "pdf",
  epub: "epub",
  docx: "word",
  md: "markdown",
  txt: "text",
};

/** Its first line is its title, and a heading. */
const STORY = `The Kettle

There was a kettle that whistled a little flat. Nobody minded, except the dog.

One evening the lid was put on the other way round, and it whistled true. The dog lay down and slept.`;

const BOOK: [string, string][] = [
  [
    "The Tower",
    `The lighthouse had not been lit for forty years. The town still set its clocks by it.

Every evening at six, somebody would look up. Then it was nearly time for supper.`,
  ],
  [
    "The Stairs",
    `There were two hundred and twelve of them. She counted every time.

Half way up was a window. From there you could see the weather coming.`,
  ],
  [
    "The Notebook",
    `She wrote down the wind. She wrote down the gulls.

After three years she was right more often than the radio.`,
  ],
];

export function createLibrary({ filled, desk, slow, readingFails }: LibraryOptions) {
  let lastId = 0;
  /** The first is the one opened or added last. */
  let kept: Kept[] = [];
  if (filled) fill();
  if (desk !== null) for (const entry of deskShelf(desk)) add(entry);
  const library = observable<Library>(list());

  function list(): Library {
    const lastOpened = kept.find(({ opened }) => opened)?.id ?? null;
    const damaged = desk === "desk-damaged" ? problem("library-damaged", "made up") : null;
    return { entries: kept.map(entryOf), lastOpened, problem: damaged };
  }

  function add(entry: Partial<Kept> & Pick<Kept, "title" | "kind">): Kept {
    lastId += 1;
    const added: Kept = {
      id: lastId,
      source: null,
      author: null,
      addedAt: Date.now(),
      chapters: [],
      state: "ready",
      place: null,
      finished: false,
      opened: false,
      ...entry,
    };
    kept = [added, ...kept];
    return added;
  }

  /** Changes an entry, and tells of it. */
  function change(id: number, changes: Partial<Kept>): Entry {
    const changed = { ...find(id), ...changes };
    kept = kept.map((entry) => (entry.id === id ? changed : entry));
    library.set(list());
    return entryOf(changed);
  }

  function find(id: number): Kept {
    const found = kept.find((entry) => entry.id === id);
    if (found === undefined) throw problem("other", `there is no document ${id}`);
    return found;
  }

  /** What becomes of an entry that is being read in, some time later. */
  function readIn(id: number, result: () => Partial<Kept>): void {
    const finish = (): void => {
      // It may have been removed meanwhile.
      if (!kept.some((entry) => entry.id === id)) return;
      change(id, readingFails === null ? result() : { state: problem(readingFails, "made up") });
    };
    setTimeout(finish, slow ? 6000 : 1500);
  }

  /** An entry in every state, the one that was opened last at the top. */
  function fill(): void {
    const ago = (minutes: number): number => Date.now() - minutes * 60_000;
    const web = { kind: "web", source: "example.org" } as const;
    add({ ...web, title: "An old article", chapters: story(), finished: true, addedAt: ago(9000) });
    add({
      title: "borrowed",
      kind: "epub",
      source: "borrowed.epub",
      state: problem("copy-protected", "made up"),
      addedAt: ago(300),
    });
    add({ ...web, title: "https://example.org/a", state: problem("page-unreachable", "made up"), addedAt: ago(200) });
    add({ title: "Notes for Tuesday", kind: "pasted", chapters: oneChapter(STORY), addedAt: ago(60) });
    add({ title: "report", kind: "pdf", source: "report.pdf", state: "reading" });
    add({
      title: "The Lighthouse",
      kind: "epub",
      source: "lighthouse.epub",
      author: "A. Keeper",
      chapters: book(),
      place: { chapter: 1, sentence: 2 },
      opened: true,
      addedAt: ago(3000),
    });
  }

  return {
    state: library.get,
    onChange: library.onChange,

    addText: (text: string, title?: string): Entry => {
      if (!/[\p{L}\p{N}]/u.test(text)) throw problem("no-words", "made up: no words");
      const chapters = oneChapter(text);
      const added = add({ title: title?.trim() || titleOf(text), kind: "pasted", chapters });
      library.set(list());
      return entryOf(added);
    },

    addStory: (): Entry => {
      const added = add({
        title: titleOf(STORY),
        kind: "text",
        source: "Read Aloud",
        chapters: story(),
      });
      library.set(list());
      return entryOf(added);
    },

    addFile: (name: string, bytes: Uint8Array): Entry => {
      const kind = KINDS[name.split(".").at(-1)?.toLowerCase() ?? ""];
      const title = withoutEnding(name);
      const added = add({ title, kind: kind ?? "text", source: name, state: "reading" });
      library.set(list());
      readIn(added.id, () => {
        if (kind === undefined) return { state: problem("unknown-file", name) };
        if (kind !== "text" && kind !== "markdown") return read(bookWithHeadings(), title);
        const text = new TextDecoder().decode(bytes);
        const chapters = oneChapter(text);
        if (chapters[0]?.sentences.length === 0) return { state: problem("no-words", name) };
        return read(chapters, titleOf(text));
      });
      return entryOf(added);
    },

    addLink: (url: string): Entry => {
      const site = URL.canParse(url) ? new URL(url).hostname : url;
      const added = add({ title: url, kind: "web", source: site, state: "reading" });
      library.set(list());
      readIn(added.id, () => read(story(), titleOf(STORY)));
      return entryOf(added);
    },

    retry: (id: number): Entry => {
      const { state, kind } = find(id);
      if (state === "ready") throw problem("other", `document ${id} has not failed`);
      if (kind !== "web") throw problem("other", `document ${id} is no link`);
      if (state === "reading") return entryOf(find(id));
      const again = change(id, { state: "reading" });
      readIn(id, () => read(story(), titleOf(STORY)));
      return again;
    },

    rename: (id: number, title: string): void => {
      if (title.trim() !== "") change(id, { title: title.trim() });
    },

    remove: (id: number): void => {
      find(id);
      kept = kept.filter((entry) => entry.id !== id);
      library.set(list());
    },

    /** Moves it to the top, as the one that was opened last. */
    noteOpened: (id: number): void => {
      const entry = { ...find(id), opened: true };
      kept = [entry, ...kept.filter((other) => other.id !== id)];
      library.set(list());
    },

    notePlace: (id: number, place: Place): void => void change(id, { place, finished: false }),
    noteFinished: (id: number): void => void change(id, { place: null, finished: true }),

    chapters: (id: number): Chapter[] => ready(find(id)).chapters,

    document: (id: number, chapter?: number): Document => {
      const { title, chapters, place } = ready(find(id));
      const here = place ?? { chapter: 0, sentence: 0 };
      const number = chapter ?? here.chapter;
      const shown = chapters[number];
      if (shown === undefined) throw problem("other", `document ${id} has no chapter ${number}`);
      return {
        id,
        title,
        chapters: chapters.map((one) => ({ title: one.title, estimatedMs: lengthOf(one.sentences) })),
        chapter: number,
        sentences: shown.sentences,
        headings: shown.headings ?? [],
        sentence: number === here.chapter ? here.sentence : 0,
      };
    },
  };
}

function withoutEnding(name: string): string {
  return name.replace(/(.)\.\w+$/, "$1");
}

function problem(kind: Problem["kind"], detail: string): Problem {
  return { kind, detail };
}

function ready(entry: Kept): Kept {
  if (entry.state !== "ready") throw problem("other", `document ${entry.id} has not been read in`);
  return entry;
}

function read(chapters: Chapter[], title: string): Partial<Kept> {
  return { state: "ready", chapters, title };
}

function oneChapter(text: string): Chapter[] {
  return [{ title: null, sentences: splitText(text) }];
}

function story(): Chapter[] {
  return [{ title: null, sentences: splitText(STORY), headings: [0] }];
}

/** Its chapters have names only in the list of them, as in some books. */
function book(): Chapter[] {
  return BOOK.map(([title, text]) => ({ title, sentences: splitText(text) }));
}

/** The name of each chapter also stands above it, and is read. */
function bookWithHeadings(): Chapter[] {
  return BOOK.map(([title, text]) => ({
    title,
    sentences: splitText(`${title}\n\n${text}`),
    headings: [0],
  }));
}

function lengthOf(sentences: readonly Sentence[]): number {
  return sentences.reduce((total, sentence) => total + sentence.estimatedMs, 0);
}

function entryOf({ id, title, kind, source, author, addedAt, ...kept }: Kept): Entry {
  const entry = { id, title, kind, source, author, addedAt };
  if (kept.state === "reading") return { ...entry, state: "reading" };
  if (kept.state !== "ready") return { ...entry, state: "failed", problem: kept.state };
  const estimatedMs = lengthOf(kept.chapters.flatMap((chapter) => chapter.sentences));
  return { ...entry, state: "ready", estimatedMs, progress: progressOf(kept, estimatedMs) };
}

function progressOf(
  { chapters, place, finished }: Pick<Kept, "chapters" | "place" | "finished">,
  wholeMs: number,
): Progress {
  if (finished) return { state: "finished" };
  if (place === null) return { state: "not-started" };
  const { chapter, sentence } = place;
  const heard = chapters
    .slice(0, chapter)
    .flatMap((one) => one.sentences)
    .concat(chapters[chapter]?.sentences.slice(0, sentence) ?? []);
  return { state: "started", leftMs: wholeMs - lengthOf(heard), chapter, chapters: chapters.length };
}
