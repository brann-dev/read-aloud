/**
 * What the screens ask of the part that does the work, and what it tells them.
 *
 * The desktop app answers through Tauri (`tauri.ts`); on a phone the computer answers what is
 * about the library, and the page itself plays (`phone/`). `fake.ts` answers from memory, for working on the screens in a browser and
 * for tests. The Rust side of every type here is in `src-tauri/src/contract.rs`: change
 * both together.
 */

export type Voice = {
  /** What `setVoice` takes, e.g. "af_heart". Never shown. */
  id: string;
  /** What a person sees, e.g. "Heart". */
  name: string;
  accent: "american" | "british" | "irish" | "scottish";
  speaker: "woman" | "man";
};

/** The speeds of reading, as many times faster than normal. */
export const SPEEDS = [0.8, 1, 1.2, 1.5, 1.75, 2] as const;
export type Speed = (typeof SPEEDS)[number];

/**
 * What the sleep timer can be set to: minutes of listening, or the end of the chapter that is
 * being read.
 */
export const SLEEP_CHOICES = ["off", 15, 30, 45, 60, "end-of-chapter"] as const;
export type SleepChoice = (typeof SLEEP_CHOICES)[number];

export type SleepTimer = {
  /** What it was set to, and "off" again once the reading has paused because of it. */
  choice: SleepChoice;
  /**
   * How many minutes are left, with the one that has begun counted whole: 1 in the last, in
   * which the voice gets quieter (not on an iPhone, which does not let a page do that). Null
   * unless `choice` is a number.
   */
  minutesLeft: number | null;
};

/** Something went wrong. The screens choose the words from `kind`; `detail` is for a report. */
export type Problem = {
  kind:
    | "offline" // no connection, or the download's server cannot be reached
    | "interrupted" // the download stopped part-way; trying again carries on from there
    | "no-space" // the disk is full
    | "damaged" // a downloaded file did not pass its check, twice
    | "no-speakers" // nothing to play sound through
    | "library-newer" // a newer version of the app wrote the library: it is left alone
    | "library-damaged" // the library's file was damaged: kept aside, and a new one begun
    // Why something that was added cannot be read (docs/ux/flows.md, section 2):
    | "unknown-file" // a kind of file the app cannot read
    | "copy-protected" // an e-book that only opens in its shop's own programs
    | "password" // a file that asks for a password before it can be read
    | "too-large" // a file or a page larger than the app takes on
    | "pictures-only" // a PDF made of pictures of pages
    | "no-article" // a page with no article on it
    | "page-unreachable" // the page could not be reached
    | "no-words" // nothing in it that could be said aloud
    // Why something could not be saved as MP3 (docs/ux/flows.md, section 5), besides "no-space":
    | "folder-gone" // the folder cannot be reached: its disk may not be plugged in
    | "folder-locked" // nothing can be written in the folder
    | "name-taken" // something else in the folder has the name that was to be made
    // Why a word cannot be said as somebody wrote it down (docs/ux/flows.md, section 6):
    | "no-word" // there is no word
    | "no-spelling" // nothing with the letters a to z in it that says how it sounds
    // Why a voice quality cannot be removed (docs/ux/flows.md, section 7):
    | "still-needed" // something is still to be saved as MP3 in it
    // Why voices that need a graphics card cannot speak (the same place):
    | "no-card" // there is none that they can use, or none any more
    | "card-busy" // other programs have too much of its memory
    | "card-trouble" // it cannot be used for another reason
    // On a phone only:
    | "computer-gone" // the computer does not answer
    | "needs-tap" // the phone plays only after another tap: press the button to carry on
    | "other";
  detail: string;
};

/** Getting the voices onto this computer: once, on first run. */
export type Setup =
  | { state: "needed"; totalBytes: number }
  | { state: "downloading"; doneBytes: number; totalBytes: number }
  | { state: "failed"; problem: Problem; doneBytes: number; totalBytes: number }
  | { state: "ready" };

/** Something in the library. Its text is not here: `open` and `view` give that. */
export type Entry = {
  id: number;
  /** Until a file or a link has been read in: the file's name without its ending, or the link. */
  title: string;
  /**
   * What it was made from. Until a file has been read in, this is a guess by its name, and
   * never "web": of what is `reading` or has `failed`, "web" is said of links and of nothing
   * else, whatever they lead to.
   */
  kind: "pasted" | "web" | "epub" | "pdf" | "word" | "markdown" | "text";
  /** Where it is from, to be shown: a site or a file name. */
  source: string | null;
  author: string | null;
  /** As `Date.now()` counts. */
  addedAt: number;
} & (
  /** Just added, and still being read in. It cannot be opened yet. */
  | { state: "reading" }
  /** It could not be read in, and stays until it is removed or tried again. */
  | { state: "failed"; problem: Problem }
  /** `estimatedMs` is a guess at the length of the whole at normal speed. */
  | { state: "ready"; estimatedMs: number; progress: Progress }
);

/** How far somebody has listened. */
export type Progress =
  | { state: "not-started" }
  /** `leftMs` is a guess at normal speed. `chapter` counts from 0, of `chapters` in all. */
  | { state: "started"; leftMs: number; chapter: number; chapters: number }
  | { state: "finished" };

export type Library = {
  /** What was opened or added last comes first. */
  entries: Entry[];
  /** The id of the one that was opened last, for the app to begin with. */
  lastOpened: number | null;
  /**
   * What is wrong with the library as a whole. "library-damaged" is said until the app is
   * closed. With any other kind what is added can be listened to, and may be gone at the
   * next start.
   */
  problem: Problem | null;
};

export type Sentence = {
  /** The sentence as written, without the white space around it. */
  text: string;
  /** Which paragraph of the chapter it is in, from 0. Sentences of one paragraph follow each other. */
  paragraph: number;
  /**
   * A guess at how long it takes to say, until it has been spoken, with the silence before the
   * next one. This one and every other guess at a length (`estimatedMs`, `leftMs`) is at normal
   * speed, whatever the speed is: the screens divide by the speed to show a time.
   */
  estimatedMs: number;
};

export type Chapter = {
  /** Null for a text that has no chapters, which is one, and for a chapter without a name. */
  title: string | null;
  estimatedMs: number;
};

/** A document with the sentences of one of its chapters: a whole book is too much to send. */
export type Document = {
  id: number;
  title: string;
  /** At least one. */
  chapters: Chapter[];
  /** Which chapter the sentences are of, from 0. */
  chapter: number;
  sentences: Sentence[];
  /**
   * The paragraphs of this chapter that are headings, by the number that `Sentence.paragraph`
   * gives them, in their order. They are read aloud like the others. Empty for a text that was
   * pasted: nothing in it says what is one.
   */
  headings: number[];
  /** Where to carry on in this chapter: where the listener was, or else the first sentence. */
  sentence: number;
};

/** The document that is being read, or would be on Play. */
export type Reading = {
  id: number;
  title: string;
  /** The chapter the voice is in. It moves on by itself at the end of one. */
  chapter: number;
};

/** A sentence of the document that is being read: `sentence` counts from 0 in its chapter. */
export type Place = { chapter: number; sentence: number };

/** One word of the sentence being spoken, and when it is said. */
export type Word = {
  /** Where the word is in the sentence's `text`, as `text.slice(start, end)` takes it. */
  start: number;
  end: number;
  /** From the start of the sentence's audio. */
  startMs: number;
  endMs: number;
};

/**
 * A sentence that has audio: which one, how far into it, and its words. These times are
 * measured in that audio, at the speed it is spoken with: nothing is to be divided.
 *
 * A long sentence begins to be heard before its end has been made. It is then sent again
 * each time there is more of it, always before the voice comes to that.
 */
export type Spoken = Place & {
  /** How far into the sentence the voice was when this was sent. */
  positionMs: number;
  /** While the end of the sentence is still being made, a guess at the length of the whole. */
  durationMs: number;
  /** Those that have been made: all of them in the end. */
  words: Word[];
};

export type Playback =
  /** Nothing has been heard since the document was opened. Play begins at the place. */
  | ({ state: "idle" } & Place)
  /**
   * The sentence is being made ready: at the start, after a jump, or when listening has caught
   * up. That can be in the middle of one, which is then `playing` again from where it was.
   */
  | ({ state: "preparing" } & Place)
  | ({ state: "playing" } & Spoken)
  | ({ state: "paused" } & Spoken)
  | { state: "finished" }
  | ({ state: "failed"; problem: Problem } & Place);

/**
 * The picture that a phone's camera is pointed at: the path of an SVG that is `size` wide and
 * high, dark on light with its margin.
 */
export type PhoneCode = { size: number; path: string };

/** A phone, or anything else with a browser, that was let in. */
export type Phone = {
  id: number;
  kind: "iphone" | "ipad" | "android" | "other";
  /** As `Date.now()` counts. */
  pairedAt: number;
};

export type Phones = {
  listening:
    | { state: "off" }
    /**
     * `address` is what to open on a phone, or null while this computer is in no network that a
     * phone could be in too. `code` has the same address in it, and lets one phone in, once. It
     * is null when it has been used or is ten minutes old: ask for another then.
     */
    | { state: "on"; address: string | null; code: PhoneCode | null }
    /** It was turned on, and cannot be. */
    | { state: "failed"; problem: Problem };
  /** The phones that may listen. The one that was added last comes first. */
  paired: Phone[];
};

/** Letting phones in the same house listen. */
export interface PhoneDoor {
  state(): Promise<Phones>;
  onChange(listener: (phones: Phones) => void): Unsubscribe;
  /** Turning it on asks for a code as well. Which of them it is holds for the next start too. */
  turn(on: boolean): Promise<void>;
  /** Another code in place of the last one. */
  newCode(): Promise<void>;
  /** This phone cannot listen any more, until it is let in again. */
  forget(id: number): Promise<void>;
}

/**
 * The sets of voices, in the order to offer them. The first is on every computer. The screens have
 * words for each (`words.quality.levels`). They are levels of quality by name, from the time when each
 * was a better copy of the same voices.
 */
export const LEVELS = ["standard", "storyteller", "ming", "qwen", "better"] as const;
export type LevelId = (typeof LEVELS)[number];

/** How well this computer keeps up with somebody who listens: "just" may wait now and then. */
export type Keeps = "well" | "just" | "not";

/**
 * What is to be expected of this computer's graphics card, by what is known of it: "perhaps" may be too
 * slow. With "no" the level cannot be had here. Sizes are in MB of 1,048,576 bytes, and `hasMb` is only there
 * where there is a card with too little.
 */
export type CardFit =
  | { fit: "looking" }
  | { fit: "well" }
  | { fit: "perhaps" }
  | {
      fit: "no";
      why: "no-card" | "too-little-memory" | "cannot-start" | "older-system";
      needsMb: number;
      hasMb: number | null;
    };

export type Level = {
  id: LevelId;
  /** What is downloaded for it, and the room it takes. */
  bytes: number;
  /** Those that it has. Two sets can have the same ones. */
  voices: Voice[];
  /** The id of the one that reads in it, or would. Each set has its own, chosen or like the last one. */
  voice: string;
  /** Whether the word that is being said is marked. The sentence is with every level. */
  marksWords: boolean;
  /**
   * Listening at normal speed, and at twice that. It is an estimate, from how fast another level
   * speaks here, unless `measured`. Null until this computer has spoken long enough to tell: `find`
   * sees to that. Of a level that needs a graphics card it is only told when that has spoken.
   */
  keepsUp: { normal: Keeps; double: Keeps; measured: boolean } | null;
  /** Null for a level that every computer can have. */
  card: CardFit | null;
} & (
  | { state: "absent" }
  | { state: "fetching"; doneBytes: number }
  /** A part of it may be here. `problem` is why it is not whole, and null when somebody stopped it. */
  | { state: "stopped"; doneBytes: number; problem: Problem | null }
  | { state: "here" }
);

export type Quality = {
  levels: Level[];
  /** The one that speaks. */
  using: LevelId;
  /** The one that will speak as soon as it is here and ready. */
  next: LevelId | null;
  /** The one that speaks does not keep up with the listener, and this one, which is here, would. */
  goBackTo: LevelId | null;
  /**
   * Some voices take a few seconds until they can begin, and the first time on a computer longer than
   * ever again.
   */
  gettingReady: { level: LevelId; first: boolean } | null;
  /** The one that was chosen cannot speak now, and why. The first one, which is `using`, does in its place. */
  standsIn: { level: LevelId; problem: Problem } | null;
};

/** Which voices read, and in which way, against how much that asks of the computer. */
export interface QualityChooser {
  state(): Promise<Quality>;
  /** All of it again when anything has changed. */
  onChange(listener: (quality: Quality) => void): Unsubscribe;
  /**
   * Has it speak, from the sentence being spoken on. One that is not here is downloaded first, and
   * speaks as soon as it is, unless another has been chosen by then. Returns at once.
   */
  choose(id: LevelId): Promise<void>;
  /** Leaves off downloading it. What is here stays, and `choose` carries on from there. */
  stop(id: LevelId): Promise<void>;
  /** Not the first. If it speaks, the first one does from then on. Refused with "still-needed". */
  remove(id: LevelId): Promise<void>;
  /**
   * Plays the recording of the voice that reads in this level, or of another one of its voices, as
   * `Backend.sample` plays those of the level in use: `onSample` then has the id of the level, or
   * `LEVEL/VOICE`. They come with the app, also for a level that is not here.
   */
  sample(id: LevelId, voice?: string): Promise<void>;
  /**
   * Finds out how fast this computer is, if that is not known, and looks at its graphics card. Nothing is
   * heard of it.
   */
  find(): Promise<void>;
  /** Stays with the level that speaks: nothing more is said of `goBackTo`, or of `standsIn`. */
  stay(): Promise<void>;
}

/** What saving a document as MP3 files would come to, with the folder and the voice of now. */
export type SavingPlan = {
  /** Where it goes: the folder's own name, and its whole path. */
  folder: { name: string; path: string };
  /**
   * What is made in that folder: for one chapter a file, such as "The Kettle.mp3", and for
   * several a folder with a file for each.
   */
  name: string;
  /** How many files it becomes. A chapter without words, a picture say, does not become one. */
  chapters: number;
  /**
   * How many of them are there already, in this voice and quality. They are kept, and not made
   * again.
   */
  there: number;
  /**
   * Files of this document that are there and do not fit: from another voice (`voices` has the
   * id of each), in another quality (`levels`), or from a version of the app that spoke otherwise.
   * They are deleted when the first new one is ready.
   */
  replaces: { files: number; voices: string[]; levels: LevelId[] } | null;
  /** The id of the voice that reads it, which is the one that is chosen now. */
  voice: string;
  /** The voice quality that is in use now. */
  level: LevelId;
  /** A guess at the length of the whole, at normal speed: it is always read at that. */
  estimatedMs: number;
  /** A guess at the room that the whole of it takes. */
  bytes: number;
  /** A guess at how long this computer will take for what is missing. Null until it has spoken. */
  takesMs: number | null;
  /** Why it cannot be saved there. */
  problem: Problem | null;
};

/** A document that is being saved as MP3 files, waits for that, or was. One for each at most. */
export type Saving = {
  /** The document's. */
  id: number;
  /** What the files are named after: the title it had when it was asked for. */
  title: string;
  chapters: number;
  /** How many of the chapters are whole. They stay, whatever happens. */
  done: number;
} & (
  /** Another one is saved first, or the voices are not ready yet. */
  | { state: "waiting" }
  /**
   * `chapter` counts from 0. `doneMs` of `wholeMs` is how far it is, by the guesses at the
   * length. `leftMs` is the time until it is there, once that can be told.
   */
  | { state: "running"; chapter: number; doneMs: number; wholeMs: number; leftMs: number | null }
  /** Somebody has stopped it. */
  | { state: "stopped" }
  | { state: "failed"; problem: Problem }
  /** `audioMs` is how long the whole of it plays. */
  | { state: "finished"; audioMs: number }
);

/**
 * Saving documents as MP3 files. One is saved at a time, and whatever is listened to comes
 * first. One that is running or waiting when the app is closed carries on at the next start.
 */
export interface Saver {
  /** In the order they were asked for. */
  state(): Promise<Saving[]>;
  /** All of them again when anything has changed. How far one is, is sent once a second at most. */
  onChange(listener: (savings: Saving[]) => void): Unsubscribe;
  /** Writes nothing. */
  plan(id: number): Promise<SavingPlan>;
  /**
   * Opens the system's own window for a folder, called `title`. Resolves when it is closed, and
   * says whether one was chosen. Everything that is saved from then on goes there: ask for the
   * plan again.
   */
  chooseFolder(title: string): Promise<boolean>;
  /**
   * Saves it as the plan says, after those that wait already. Whoever asks for this has been
   * told what is replaced. Refused with a problem of the plan.
   */
  start(id: number): Promise<void>;
  /** The chapters that are whole stay. */
  stop(id: number): Promise<void>;
  /** Goes on with one that was stopped or has failed: in the folder, voice and quality it had. */
  carryOn(id: number): Promise<void>;
  /** Takes it off the list. The files stay. */
  dismiss(id: number): Promise<void>;
  /** Shows the files in the system's file window. Refused with "folder-gone" when they are not there. */
  show(id: number): Promise<void>;
  /** The same for the files that the plan finds to be there already. */
  showPlanned(id: number): Promise<void>;
}

/** A word of the person's own, and how it is said, both as they typed them: "Nguyen", "win". */
export type OwnWord = { word: string; said: string };

/**
 * Words that the person has said how to say. They hold for everything that is read, here, on a
 * phone and in what is saved from then on. The text on the screen stays as it is written.
 */
export interface OwnWords {
  /** By the alphabet. */
  state(): Promise<OwnWord[]>;
  /** All of them again when anything has changed. */
  onChange(listener: (words: OwnWord[]) => void): Unsubscribe;
  /**
   * Has the word said so from now on, also when it is in the list already. With `before`, it is
   * that one that is changed. A sentence that is being read and has the word in it is said again.
   * Refused with "no-word" or "no-spelling".
   */
  set(own: OwnWord, before?: string): Promise<void>;
  forget(word: string): Promise<void>;
  /**
   * Says what `said` spells, in the voice that is chosen, and keeps nothing. For the rest it is as
   * `Backend.sample`: what is being read pauses, `onSample` tells `said` while it sounds, and
   * `stopSample` ends it. Not before the voices are ready.
   */
  hear(said: string): Promise<void>;
}

/** The version of the app that runs, and what is known of a newer one. */
export type Updates = { version: string; newer: NewVersion };

export type NewVersion =
  /** This copy was not installed, as while the app is worked on: nothing is looked for. */
  | { state: "off" }
  /** Nobody has looked yet. */
  | { state: "unknown" }
  | { state: "looking" }
  /** There was none newer than this one when somebody last looked. */
  | { state: "newest" }
  /** `totalBytes` is null when the server does not say. */
  | { state: "fetching"; version: string; doneBytes: number; totalBytes: number | null }
  /** It is on this computer, and takes this one's place with `restart`. */
  | { state: "ready"; version: string }
  | { state: "restarting"; version: string }
  /**
   * The person has to get it from the page that `openPage` shows: this copy is one that does
   * not replace itself, or it tried to, and `problem` is why it could not.
   */
  | { state: "by-hand"; version: string; problem: Problem | null }
  /**
   * Looking or fetching failed. "damaged" is a file that was not what the app's maker signed:
   * it was thrown away. Shown where somebody looks for it, and nowhere else.
   */
  | { state: "failed"; problem: Problem };

/**
 * Newer versions of the app. It looks by itself after a start, once a day at most, and fetches
 * what it finds.
 */
export interface Updater {
  state(): Promise<Updates>;
  onChange(listener: (updates: Updates) => void): Unsubscribe;
  /** Looks now. Returns at once; what comes of it is told through `onChange`. */
  look(): Promise<void>;
  /** With a version that is `ready`: closes the app, and starts it again as that version. */
  restart(): Promise<void>;
  /** Shows the page with the newest version in the person's browser. */
  openPage(): Promise<void>;
}

export type Unsubscribe = () => void;

export interface Backend {
  setup(): Promise<Setup>;
  /** Starts or carries on the download. Progress and the result come through `onSetup`. */
  startSetup(): Promise<void>;
  onSetup(listener: (setup: Setup) => void): Unsubscribe;

  /** In the order to offer them. They can be chosen, and their samples heard, before setup is ready. */
  voices(): Promise<Voice[]>;
  /** The id of the voice in use. */
  voice(): Promise<string>;
  /** Takes effect from the sentence being spoken: it is spoken again in the new voice. */
  setVoice(id: string): Promise<void>;
  /** There are other voices than before, or another one of them reads, because of the set in use. */
  onVoices(listener: () => void): Unsubscribe;
  /**
   * Plays the recording of a voice that comes with the app, about four seconds. What is
   * being read pauses, and does not go on by itself. Another sample takes this one's place,
   * and `play` stops it. Resolves when it sounds; rejects with "no-speakers" if it cannot.
   */
  sample(voiceId: string): Promise<void>;
  stopSample(): Promise<void>;
  /**
   * The id of the voice, or of the level of voice quality, whose sample sounds now, or what is said
   * to try how a word is said, or null when none of them does any more.
   */
  onSample(listener: (voiceId: string | null) => void): Unsubscribe;
  speed(): Promise<Speed>;
  /** Takes effect as a new voice does, and is kept for the next start. */
  setSpeed(speed: Speed): Promise<void>;

  library(): Promise<Library>;
  /**
   * The whole of it again when anything in it has changed. How far somebody has listened
   * changes all the time, and is sent every few seconds only.
   */
  onLibrary(listener: (library: Library) => void): Unsubscribe;
  /** Without a title it is called by its first line. Refused with "no-words" if it has none. */
  addText(text: string, title?: string): Promise<Entry>;
  /** Adds the short story that comes with the app. */
  addStory(): Promise<Entry>;
  /**
   * Adds a file that was dropped or chosen. This and `addLink` return at once with an entry
   * that is still `reading`; that it is `ready` or has `failed` comes through `onLibrary`.
   * Several are read in one after another, in the order they were added: wait for each answer
   * before adding the next one to keep that order.
   */
  addFile(name: string, bytes: Uint8Array): Promise<Entry>;
  /** `url` with its `https://` or `http://`. One without any is a page that cannot be reached. */
  addLink(url: string): Promise<Entry>;
  /**
   * Tries a link that has failed once more. It is `reading` again. A file is refused, and its
   * entry stays as it is: what was in it is not kept, and the person has to add it again.
   */
  retry(id: number): Promise<Entry>;
  /** A title with nothing but white space changes nothing. */
  rename(id: number, title: string): Promise<void>;
  /** Takes it out for good. If it is being read, that stops. */
  remove(id: number): Promise<void>;

  /**
   * Makes this the document that is read, at the chapter and sentence the listener was at.
   * Whatever was playing stops; `play` starts this one.
   */
  open(id: number): Promise<Document>;
  /**
   * The same document to look at, with the sentences of any chapter, or of the one the
   * listener is at when none is given. What is being read does not change.
   */
  view(id: number, chapter?: number): Promise<Document>;
  /** Null when nothing has been opened since the start, or what was open has been removed. */
  reading(): Promise<Reading | null>;
  /** Another document, another chapter or another title. It comes before the playback in it. */
  onReading(listener: (reading: Reading | null) => void): Unsubscribe;

  /** Plays from a place, or carries on from where it was when none is given. */
  play(place?: Place): Promise<void>;
  pause(): Promise<void>;
  playback(): Promise<Playback>;
  onPlayback(listener: (playback: Playback) => void): Unsubscribe;

  /** It is off at every start. */
  sleepTimer(): Promise<SleepTimer>;
  /**
   * When the minutes are over the reading pauses at the end of the sentence that is being said,
   * and with "end-of-chapter" where the chapter ends. It is then `paused` at the sentence that
   * comes next, and the timer is off. Only listening counts: it stays as it is through a pause,
   * a sample and a change of document. Choosing the same minutes again begins them anew. What
   * it was set to comes through `onSleepTimer`.
   */
  setSleepTimer(choice: SleepChoice): Promise<void>;
  /** When it was set, when another minute has begun, and when it is off again. */
  onSleepTimer(listener: (timer: SleepTimer) => void): Unsubscribe;

  /** Null on a phone: phones are let in at the computer. */
  readonly phones: PhoneDoor | null;
  /** Null on a phone: the files are made at the computer, and are on its disk. */
  readonly saver: Saver | null;

  /** Null on a phone: what it shows comes from the computer. */
  readonly updates: Updater | null;
  /** Null on a phone: the voices are the computer's. */
  readonly quality: QualityChooser | null;

  /** Null on a phone: the computer does the speaking, and has the list. */
  readonly ownWords: OwnWords | null;

  /** The licences of everything the app is made of: about a megabyte of plain text. */
  licences(): Promise<string>;
}

/**
 * How the Tauri backend is reached. Commands take and return the types above as JSON. One
 * that is refused rejects with a `Problem`.
 *
 * | Backend       | Command           | Arguments                              |
 * | ------------- | ----------------- | -------------------------------------- |
 * | setup         | `setup`           |                                        |
 * | startSetup    | `start_setup`     |                                        |
 * | voices        | `voices`          |                                        |
 * | voice         | `voice`           |                                        |
 * | setVoice      | `set_voice`       | `{ id }`                               |
 * | sample        | `sample`          | `{ id }`                               |
 * | stopSample    | `stop_sample`     |                                        |
 * | speed         | `speed`           |                                        |
 * | setSpeed      | `set_speed`       | `{ speed }`                            |
 * | library       | `library`         |                                        |
 * | addText       | `add_text`        | `{ text }` or `{ text, title }`        |
 * | addStory      | `add_story`       |                                        |
 * | addFile       | `add_file`        | the bytes, and a header `name` (below) |
 * | addLink       | `add_link`        | `{ url }`                              |
 * | retry         | `retry`           | `{ id }`                               |
 * | rename        | `rename`          | `{ id, title }`                        |
 * | remove        | `remove`          | `{ id }`                               |
 * | open          | `open`            | `{ id }`                               |
 * | view          | `view`            | `{ id }` or `{ id, chapter }`          |
 * | reading       | `reading`         |                                        |
 * | play          | `play`            | `{ place }` or `{}`                    |
 * | pause         | `pause`           |                                        |
 * | playback      | `playback`        |                                        |
 * | sleepTimer    | `sleep_timer`     |                                        |
 * | setSleepTimer | `set_sleep_timer` | `{ choice }`                           |
 * | phones.state  | `phones`          |                                        |
 * | phones.turn   | `set_phones`      | `{ on }`                               |
 * | phones.newCode| `new_phone_code`  |                                        |
 * | phones.forget | `forget_phone`    | `{ id }`                               |
 * | saver.state   | `savings`         |                                        |
 * | saver.plan    | `saving_plan`     | `{ id }`                               |
 * | saver.chooseFolder | `choose_saving_folder` | `{ title }`                  |
 * | saver.start   | `start_saving`    | `{ id }`                               |
 * | saver.stop    | `stop_saving`     | `{ id }`                               |
 * | saver.carryOn | `carry_on_saving` | `{ id }`                               |
 * | saver.dismiss | `dismiss_saving`  | `{ id }`                               |
 * | saver.show    | `show_saved`      | `{ id }`                               |
 * | saver.showPlanned | `show_planned` | `{ id }`                              |
 * | updates.state | `updates`         |                                        |
 * | updates.look  | `look_for_update` |                                        |
 * | updates.restart | `restart_to_update` |                                    |
 * | updates.openPage | `open_update_page` |                                    |
 * | quality.state | `quality`         |                                        |
 * | quality.choose | `choose_quality` | `{ id }`                               |
 * | quality.stop  | `stop_quality`    | `{ id }`                               |
 * | quality.remove | `remove_quality` | `{ id }`                               |
 * | quality.sample | `sample_quality` | `{ id }`                               |
 * | quality.sample with a voice | `sample_voice_of` | `{ id, voice }`          |
 * | quality.find  | `try_quality`     |                                        |
 * | quality.stay  | `stay_with_quality` |                                      |
 * | ownWords.state | `own_words`      |                                        |
 * | ownWords.set  | `set_own_word`    | `{ word, said }` or with `before`      |
 * | ownWords.forget | `forget_own_word` | `{ word }`                           |
 * | ownWords.hear | `hear_spelled`    | `{ said }`                             |
 * | licences      | `licences`        |                                        |
 *
 * A file is sent as the raw body of the call, since as JSON every byte would be a number
 * written out, and a body that comes as JSON is refused. Its name goes in the header,
 * percent-encoded because a header can only hold ASCII.
 *
 * Events: `setup` carries a `Setup`, `library` a `Library`, `reading` a `Reading` or null,
 * `playback` a `Playback`, `sample` the id of a voice or a level, a spelling or null, `sleep-timer` a
 * `SleepTimer`, `phones` a `Phones`, `savings` a list of `Saving`, `updates` an `Updates`, `quality` a
 * `Quality`, `own-words` a list of `OwnWord`.
 *
 * On a phone the commands about the library go to the computer as `POST /api/COMMAND`, with
 * the same arguments and answers. What is played there is the page's own affair:
 * `src/phone/backend.ts` has which is which.
 */
export const TAURI_EVENTS = {
  setup: "setup",
  library: "library",
  reading: "reading",
  playback: "playback",
  sample: "sample",
  sleepTimer: "sleep-timer",
  phones: "phones",
  savings: "savings",
  updates: "updates",
  quality: "quality",
  ownWords: "own-words",
} as const;
