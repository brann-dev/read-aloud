/**
 * A backend that makes everything up: for working on the screens in a browser, and for
 * tests. The address bar forces a state, and states can be combined with a comma:
 *
 * - `?fake=ready`       the voices are there already
 * - `?fake=slow`        a slow download, and sentences that take longer to prepare than to say:
 *   the first half of one is heard while the second is made
 * - `?fake=offline`     the download fails; so do `no-space`, `damaged`, `interrupted`, `other`
 * - `?fake=no-speakers` the voices are there, and nothing to play them through
 * - `?fake=library`     the voices are there, and in the library is something of every sort
 * - `?fake=desk`        the voices are there, and the library is the one of the wireframes;
 *   `desk-reading-in`, `desk-errors` and `desk-damaged` add to it (`fakeDesk.ts`)
 * - `?fake=copy-protected` files and links cannot be read in; so do `unknown-file`,
 *   `password`, `too-large`, `pictures-only`, `no-article`, `page-unreachable`, `no-words`,
 *   and `unreadable` for a reason that has no name
 * - `?fake=phone`       the screens as on a phone; at the computer, `phones` has some in the
 *   list, `used` lets another in, with `no-network` it is in none, and with `phones-fail`
 *   none can be let in
 * - `?fake=saving`      a book is being saved as MP3, with another text behind it; it is
 *   `saving-stopped`, `saving-done`, or the disk is full (`saving-full`). `there-some`,
 *   `there-all`, `there-other-voice`, `there-something-else` and `there-no-folder` say what is in
 *   the folder that something is to be saved in (`fakeSaver.ts`)
 * - `?fake=tap`         the voice stops after a sentence, as on a phone that wants a tap
 * - `?fake=update`      a newer version is ready; with `update-by-hand` the person has to get it,
 *   with `update-stuck` it cannot be put in place, and Check for updates finds one with
 *   `update-comes`, and fails with `update-offline`, `update-interrupted`, `update-damaged`,
 *   `update-no-space` and `update-other`
 * - `?fake=better`      the better voice quality is in use; with `better-here` it is here and not in
 *   use, with `better-coming` on its way, with `better-stopped` a part of it is here, and with
 *   `better-behind` this computer does not keep up with it. With `better-offline`,
 *   `better-no-space` and `better-damaged` it cannot be had, and with `better-needed` not be
 *   removed. `slow-computer` is one that is too slow for it (`fakeQuality.ts`)
 * - `?fake=words`       some words are in the list of how words are said
 *
 * It follows the Rust side where the contract leaves room: a sentence paused before it was
 * ready has a length of 0 and no words.
 */
import { DESK_STATES } from "./fakeDesk";
import { createLibrary, READING_FAILURES } from "./fakeLibrary";
import type { LibraryOptions } from "./fakeLibrary";
import { createPhoneDoor } from "./fakePhones";
import type { PhonesOptions } from "./fakePhones";
import { createPlayer } from "./fakePlayer";
import type { PlayerOptions } from "./fakePlayer";
import { createQuality, QUALITY_STATES } from "./fakeQuality";
import type { QualityOptions } from "./fakeQuality";
import { createSaver, SAVING_FOLDERS, SAVING_STATES } from "./fakeSaver";
import type { SaverOptions } from "./fakeSaver";
import { createUpdater, UPDATE_STATES } from "./fakeUpdates";
import type { UpdateOptions } from "./fakeUpdates";
import { createOwnWords } from "./fakeWords";
import type { WordsOptions } from "./fakeWords";
import { observable } from "./observable";
import type { Backend, Setup, Voice } from "./types";

const DOWNLOAD_FAILURES = ["offline", "interrupted", "no-space", "damaged", "other"] as const;

export type FakeOptions = LibraryOptions &
  PhonesOptions &
  PlayerOptions &
  QualityOptions &
  SaverOptions &
  UpdateOptions &
  WordsOptions & {
    ready: boolean;
    downloadFails: (typeof DOWNLOAD_FAILURES)[number] | null;
  };

const TOTAL_BYTES = 99_000_000;
const DOWNLOAD_TICK_MS = 100;

/** As long as the real one is, so that the page is seen to bear it. */
const LICENCES = `${"=".repeat(40)}
Read Aloud, and what it is made of
${"=".repeat(40)}

Read Aloud is free software under the Apache License, version 2.0. This text is made up:
<b>it is no markup</b>, and stays as it is written.

${"Permission is hereby granted, free of charge, to any person obtaining a copy of this software.\n".repeat(11_000)}
The end of the licences.
`;

const VOICES: Voice[] = [
  { id: "af_heart", name: "Heart", accent: "american", speaker: "woman" },
  { id: "bf_emma", name: "Emma", accent: "british", speaker: "woman" },
  { id: "am_michael", name: "Michael", accent: "american", speaker: "man" },
  { id: "af_bella", name: "Bella", accent: "american", speaker: "woman" },
  { id: "bm_george", name: "George", accent: "british", speaker: "man" },
  { id: "af_nicole", name: "Nicole", accent: "american", speaker: "woman" },
  { id: "am_fenrir", name: "Fenrir", accent: "american", speaker: "man" },
  { id: "bf_isabella", name: "Isabella", accent: "british", speaker: "woman" },
  { id: "am_puck", name: "Puck", accent: "american", speaker: "man" },
  { id: "bm_fable", name: "Fable", accent: "british", speaker: "man" },
  { id: "af_sarah", name: "Sarah", accent: "american", speaker: "woman" },
  { id: "bm_lewis", name: "Lewis", accent: "british", speaker: "man" },
];

export function fakeOptions(search: string): FakeOptions {
  const asked = new Set((new URLSearchParams(search).get("fake") ?? "").split(","));
  const noSpeakers = asked.has("no-speakers");
  const filled = asked.has("library");
  const desk = DESK_STATES.find((state) => asked.has(state)) ?? null;
  const unread = Object.entries(READING_FAILURES).find(([name]) => asked.has(name));
  return {
    ready: asked.has("ready") || noSpeakers || filled || desk !== null,
    slow: asked.has("slow"),
    noSpeakers,
    filled,
    desk,
    downloadFails: DOWNLOAD_FAILURES.find((kind) => asked.has(kind)) ?? null,
    readingFails: unread?.[1] ?? null,
    phone: asked.has("phone"),
    paired: asked.has("phones"),
    noNetwork: asked.has("no-network"),
    phonesFail: asked.has("phones-fail"),
    used: asked.has("used"),
    wantsTap: asked.has("tap"),
    savings: SAVING_STATES.find((state) => asked.has(state)) ?? null,
    saveFolder: SAVING_FOLDERS.find((state) => asked.has(state)) ?? null,
    update: UPDATE_STATES.find((state) => asked.has(state)) ?? null,
    quality: QUALITY_STATES.find((state) => asked.has(state)) ?? null,
    slowComputer: asked.has("slow-computer"),
    ownWords: asked.has("words"),
  };
}

export function createFakeBackend(options: FakeOptions): Backend {
  const download = createDownload(options);
  const library = createLibrary(options);
  const player = createPlayer(options, library);
  const quality = options.phone ? null : createQuality(options, player);
  return {
    setup: async () => download.state(),
    startSetup: async () => download.start(),
    onSetup: download.onChange,

    voices: async () => VOICES,
    voice: async () => player.voice(),
    setVoice: async (id) => player.setVoice(id),
    sample: async (id) => player.sample(id),
    stopSample: async () => player.stopSample(),
    onSample: player.onSample,
    speed: async () => player.speed(),
    setSpeed: async (speed) => player.setSpeed(speed),

    library: async () => library.state(),
    onLibrary: library.onChange,
    addText: async (text, title) => library.addText(text, title),
    addStory: async () => library.addStory(),
    addFile: async (name, bytes) => library.addFile(name, bytes),
    addLink: async (url) => library.addLink(url),
    retry: async (id) => library.retry(id),
    rename: async (id, title) => {
      library.rename(id, title);
      player.rename(id, title);
    },
    remove: async (id) => {
      library.remove(id);
      player.close(id);
    },

    open: async (id) => player.open(id),
    view: async (id, chapter) => library.document(id, chapter),
    reading: async () => player.reading(),
    onReading: player.onReading,

    play: async (place) => player.play(place),
    pause: async () => player.pause(),
    playback: async () => player.state(),
    onPlayback: player.onChange,

    sleepTimer: async () => player.sleep.state(),
    setSleepTimer: async (choice) => player.sleep.set(choice),
    onSleepTimer: player.sleep.onChange,

    phones: options.phone ? null : createPhoneDoor(options),
    saver: options.phone ? null : createSaver(options, library, player.voice),
    updates: options.phone ? null : createUpdater(options),
    quality,
    ownWords: options.phone ? null : createOwnWords(options, player.sample),

    licences: async () => LICENCES,
  };
}

function createDownload({ ready, slow, downloadFails }: FakeOptions) {
  const setup = observable<Setup>(
    ready ? { state: "ready" } : { state: "needed", totalBytes: TOTAL_BYTES },
  );
  const bytesPerTick = TOTAL_BYTES / (slow ? 600 : 60);
  // Offline there is nothing to fetch; the other failures come part-way.
  const failsAt = downloadFails === "offline" ? 0 : TOTAL_BYTES * 0.4;
  let timer: ReturnType<typeof setInterval> | undefined;

  function step(doneBytes: number): void {
    if (downloadFails !== null && doneBytes >= failsAt) {
      stop();
      const problem = { kind: downloadFails, detail: `made up: the download failed (${downloadFails})` };
      setup.set({ state: "failed", problem, doneBytes, totalBytes: TOTAL_BYTES });
    } else if (doneBytes >= TOTAL_BYTES) {
      stop();
      setup.set({ state: "ready" });
    } else {
      setup.set({ state: "downloading", doneBytes, totalBytes: TOTAL_BYTES });
    }
  }

  function stop(): void {
    clearInterval(timer);
    timer = undefined;
  }

  return {
    state: setup.get,
    onChange: setup.onChange,
    start: (): void => {
      const before = setup.get();
      if (before.state === "ready" || timer !== undefined) return;
      let doneBytes = before.state === "needed" ? 0 : before.doneBytes;
      setup.set({ state: "downloading", doneBytes, totalBytes: TOTAL_BYTES });
      timer = setInterval(() => step((doneBytes += bytesPerTick)), DOWNLOAD_TICK_MS);
    },
  };
}
