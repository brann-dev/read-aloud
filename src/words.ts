/**
 * Every word a person sees or hears from a screen reader, in one place, so that the app can
 * be translated. A phrase with a number in it is a function: word order differs between
 * languages.
 *
 * The app never says "model", "inference" or "GPU"; `docs/ux/flows.md` has the rules.
 */
import type {
  Entry,
  Level,
  LevelId,
  Phone,
  Problem,
  Saving,
  SavingPlan,
  Voice,
} from "./backend/types";
import { splitDuration } from "./duration";

/**
 * Which device shows the words. The few that speak of "this computer" are others on a phone.
 * It is said once, before the first of them is shown.
 */
let here: "computer" | "phone" = "computer";

export function speakOn(device: typeof here): void {
  here = device;
}

const megabytes = (bytes: number): number => Math.round(bytes / 1_000_000);
const twoDigits = (value: number): string => String(value).padStart(2, "0");

const voiceKinds: Record<Voice["accent"], Record<Voice["speaker"], string>> = {
  american: { woman: "American woman", man: "American man" },
  british: { woman: "British woman", man: "British man" },
  irish: { woman: "Irish woman", man: "Irish man" },
  scottish: { woman: "Scottish woman", man: "Scottish man" },
};

const madeFrom: Record<Entry["kind"], string> = {
  pasted: "Pasted text",
  web: "Web page",
  epub: "EPUB",
  pdf: "PDF",
  word: "Word",
  markdown: "Markdown",
  text: "Text",
};

const phoneNames: Record<Phone["kind"], string> = {
  iphone: "iPhone",
  ipad: "iPad",
  android: "Android phone",
  other: "Another device",
};

/** The sets of voices: what each is, and what it is beside the others. */
const levels: Record<LevelId, { name: string; about: string }> = {
  standard: { name: "Standard", about: "Comes with Read Aloud, and suits every computer." },
  storyteller: {
    name: "Storyteller",
    about:
      "Twelve other voices. They read with more life in them, as somebody does who tells a story.",
  },
  ming: {
    name: "Audiobook",
    about: "Four voices that read as somebody does who reads books for a living.",
  },
  qwen: {
    name: "Characters",
    about:
      "Nine voices, each with a character of its own: an old storyteller, a Scotsman, a man from London.",
  },
  better: {
    name: "Standard in full detail",
    about: "The same voices in full detail. Standard is a smaller copy of them.",
  },
};

const timeLeft = (ms: number): string => {
  // Rounded up, so that it says "1 sec left" and not "0 sec left" while the voice speaks.
  const { hours, minutes, seconds } = splitDuration(Math.ceil(ms / 1000) * 1000);
  if (hours > 0) return `${hours} h ${minutes} min left`;
  if (minutes > 0 && seconds === 0) return `${minutes} min left`;
  if (minutes > 0) return `${minutes} min ${twoDigits(seconds)} left`;
  return `${seconds} sec left`;
};

/** For something that takes long, and is only guessed: "35 min", "2 h 30 min", "4 h". */
const roughly = (ms: number): string => {
  const minutes = Math.ceil(ms / 60_000);
  if (minutes <= 10) return `${minutes} min`;
  if (minutes < 58) return `${5 * Math.round(minutes / 5)} min`;
  if (minutes >= 175) return `${Math.round(minutes / 60)} h`;
  const tens = Math.round(minutes / 10);
  const rest = 10 * (tens % 6);
  return rest === 0 ? `${tens / 6} h` : `${Math.floor(tens / 6)} h ${rest} min`;
};

const room = (bytes: number): string =>
  bytes < 995_000_000
    ? `${Math.max(1, megabytes(bytes))} MB`
    : `${(bytes / 1_000_000_000).toFixed(1)} GB`;

/** "24 of 68 MB", and "1.2 of 2.7 GB". */
const partOf = (doneBytes: number, bytes: number): string =>
  bytes < 995_000_000
    ? `${megabytes(doneBytes)} of ${megabytes(bytes)} MB`
    : `${(doneBytes / 1_000_000_000).toFixed(1)} of ${(bytes / 1_000_000_000).toFixed(1)} GB`;

/**
 * Of a graphics card, as its box has it: "8 GB" are 8 times 1024 MB. What is needed is rounded up to a
 * half, and what there is down, so that the two never seem to fit when they do not.
 */
const cardNeeds = (mb: number): string => `${Math.ceil((mb / 1024) * 2) / 2} GB`;
const cardHas = (mb: number): string => `${Math.floor((mb / 1024) * 10) / 10} GB`;

const both = (names: readonly string[]): string =>
  names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;

export const words = {
  appName: "Read Aloud",
  /** The name as it is drawn: the second word carries the mark of the word being spoken. */
  appNameParts: ["Read", "Aloud"],
  windowTitle: (title: string) => `${title} · Read Aloud`,
  tryAgain: "Try again",
  details: "Details",
  close: "Close",
  cancel: "Cancel",

  welcome: {
    /** One word carries the mark the text uses, so it is seen once before it is needed. */
    line: { before: "Listen to ", marked: "anything", after: " you’d rather not read." },
    get promise() {
      return here === "phone"
        ? "Everything stays on your computer and this phone."
        : "Everything stays on this computer.";
    },
    start: "Get started",
    firstStep: (totalBytes: number) =>
      `Sets up the voices first: ${megabytes(totalBytes)} MB, about a minute.`,
  },

  setup: {
    progress: (doneBytes: number, totalBytes: number) =>
      `Getting the voices ready: ${megabytes(doneBytes)} of ${megabytes(totalBytes)} MB`,
    /** After the download has stopped: how far it came. */
    stopped: (doneBytes: number, totalBytes: number) =>
      `Voices: ${megabytes(doneBytes)} of ${megabytes(totalBytes)} MB`,
    progressName: "Getting the voices ready",
    /** With everything downloaded the voices are only being opened: no figures then. */
    almostReady: (doneBytes: number, totalBytes: number) =>
      doneBytes < totalBytes
        ? `Almost ready: ${megabytes(doneBytes)} of ${megabytes(totalBytes)} MB`
        : "Almost ready…",
    done: "The voices are ready.",
  },

  pickVoice: {
    title: "Pick a voice",
    lede: "Press one to hear it. You can change it later.",
    use: "Use this voice",
  },

  library: {
    name: "Library",
    dropHint: "or drop a file anywhere",
    empty: "What you add will be listed here.",
    /** Where something is from: the site, or what kind of file it was and who wrote it. */
    from: ({ kind, source, author }: Pick<Entry, "kind" | "source" | "author">): string => {
      if (kind === "web") return source ?? madeFrom.web;
      // The short story: it is from the app, and not a file somebody had.
      if (source === words.appName) return source;
      return author === null ? madeFrom[kind] : `${madeFrom[kind]}, ${author}`;
    },
    link: "Link",
    fromAndLength: (from: string, length: string) => `${from} · ${length}`,
    notStarted: "Not started",
    finished: "Finished",
    readingIn: "Reading it in…",
    playing: (left: string) => `Playing, ${left}`,
    playingChapter: (chapter: number, chapters: number) =>
      `Playing, chapter ${chapter + 1} of ${chapters}`,

    /** Saving is for the computer only. */
    more: (title: string) =>
      here === "phone" ? `Rename or remove “${title}”` : `Rename, save or remove “${title}”`,
    rename: "Rename",
    newTitle: "Title",
    save: "Save",
    remove: "Remove",
    removeQuestion: (title: string) => `Remove “${title}” from the library?`,
    removeNote: "To listen to it again you would have to add it again.",
    keep: "Keep it",

    problem: (kind: Problem["kind"]): string => {
      switch (kind) {
        case "library-newer":
        case "library-damaged":
          return words.problem(kind, null);
        case "no-space":
          return `${here === "phone" ? "The" : "This"} computer has no free space left. What you add may be gone the next time you open Read Aloud.`;
        default:
          return "Your library can’t be saved just now. What you add may be gone the next time you open Read Aloud.";
      }
    },
    announce: {
      added: (titles: readonly string[]) => `Added: ${titles.join(", ")}`,
      failed: (title: string, why: string) => `${title}: ${why}`,
      removed: (title: string) => `Removed: ${title}`,
    },
  },

  add: {
    add: "Add",
    question: "What would you like to hear?",
    ways: "Ways to add",
    file: "Choose a file",
    text: "Paste text",
    link: "Paste a link",
    story: "Try a short story",
    about: {
      text: "A letter, an email, a recipe",
      link: "An article on the web",
      story: "It comes with the app",
    },
    dropHere: "Drop a file here",
    kinds: "PDF, EPUB, Word, Markdown and text files",
    dropAnywhere: "Drop to add",
    dropSlot: "It will go here",
    textField: "Text",
    titleField: "Title",
    linkField: "Link",
    linkNote: "The article on that page is added, without the menus and adverts.",
    noWords: "There are no words in this to read.",
    noLink: "That is not a link. A link looks like example.com/an-article.",
    notAdded: (names: readonly string[]) => `Not added: ${names.join(", ")}`,
  },

  text: {
    text: "The text",
    listen: "Listen to this",
    listenChapter: "Listen to this chapter",
    keepsPlace: (title: string) => `${title} will keep its place.`,
    readingIn: "The text will be here in a moment.",
    backToReading: "Back to where it’s reading",
    theEnd: "The end.",
    listenAgain: "Listen again",
    backToLibrary: "Back to the library",
    next: "Next in the library",
  },

  chapters: {
    all: "Chapters",
    of: (chapter: number, chapters: number) => `Chapter ${chapter + 1} of ${chapters}`,
    /** For a chapter without a name of its own. */
    unnamed: (chapter: number) => `Chapter ${chapter + 1}`,
    previous: "Previous chapter",
    next: "Next chapter",
  },

  player: {
    controls: "Player",
    empty: "What you are listening to will play here.",
    showText: (title: string, where: string) => `${title}, ${where}. Show the text`,
    length: (ms: number): string => {
      // Seconds are rounded up as "left" is, so that the two agree before the voice starts.
      const whole = Math.ceil(ms / 1000) * 1000;
      const { hours, minutes, seconds } = splitDuration(whole);
      if (hours > 0) return `${hours} h ${minutes} min`;
      if (minutes > 0) return `${Math.round(whole / 60_000)} min`;
      return `${seconds} sec`;
    },
    timeSoFar: (ms: number): string => {
      const { hours, minutes, seconds } = splitDuration(ms);
      return hours > 0
        ? `${hours}:${twoDigits(minutes)}:${twoDigits(seconds)}`
        : `${minutes}:${twoDigits(seconds)}`;
    },
    timeLeft,
    timeDone: "finished",
    play: "Play",
    pause: "Pause",
    /** On a phone that did not go on by itself. */
    carryOn: "Tap to carry on",
    back: "Back a sentence",
    forward: "Skip a sentence",
    gettingReady: "Getting ready…",
    catchingUp: "Catching up…",

    voice: "Voice",
    /** With something open, the voice that is chosen reads on in it at once. */
    voiceHint: (open: boolean): string =>
      open
        ? "Play a sample. The voice you choose reads on at once."
        : "Play a sample, or choose a voice.",
    voiceKind: ({ accent, speaker }: Voice): string => voiceKinds[accent][speaker],
    voiceNow: "Reading now",
    sample: (name: string) => `Play a sample of ${name}`,
    stopSample: (name: string) => `Stop the sample of ${name}`,
    samplePlaying: "Playing",

    speed: "Speed",
    times: (speed: number) => `${speed}×`,
    normalSpeed: "Normal",

    sleepTimer: "Sleep timer",
    sleepOff: "Off",
    /** On the list, and on the button while it counts down. */
    sleepMinutes: (minutes: number) => `${minutes} minutes`,
    sleepLeft: (minutes: number) => `${minutes} min`,
    sleepAtChapterEnd: "End of chapter",
    noChapters: "This one has no chapters",
    get sleepNote() {
      // Only its own buttons change how loud an iPhone is.
      return here === "phone" ? "It pauses where a sentence ends." : "The last minute fades out.";
    },

    announce: {
      ready: "Ready to play",
      playing: "Playing",
      paused: "Paused",
      speed: (speed: number) => `Speed ${speed}×`,
    },
  },

  settings: {
    title: "Settings",
    textSize: "Text size",
    textSizes: { small: "Small", medium: "Medium", large: "Large", largest: "Extra large" },
    appearance: "Appearance",
    appearances: {
      get system() {
        return here === "phone" ? "The same as this phone" : "The same as this computer";
      },
      light: "Light",
      dark: "Dark",
    },
    about: "About",
    version: (version: string) => `Version ${version}`,
    /** The same words are in docs/privacy.md, which has the particulars. A test compares them. */
    get stays() {
      const where = here === "phone" ? "on your computer and this phone" : "on this computer";
      return `What you add and what you listen to stays ${where}. Read Aloud reports nothing about you or your documents to anybody.`;
    },
    madeOf:
      "Read Aloud is free software under the Apache License 2.0. It writes MP3 files with LAME, under the GNU Lesser General Public License.",
    licences: "Licences",
    licencesLede: "Everything Read Aloud is made of, and the terms it comes with.",
    toSettings: "Back to Settings",
    get goesOnline() {
      const who = here === "phone" ? "The computer" : "It";
      return `${who} goes online for three things only: to fetch the voices, once, and other sets of them if you ask for one; to fetch a page when you add its link; and, once a day at most, to see whether there is a newer version of Read Aloud, and fetch it.`;
    },
  },

  /** At the computer: which voices read, and in which way, against how much that asks of it. */
  quality: {
    title: "Sets of voices",
    lede: "Each set reads in a way of its own. Hear them, and take what you like to listen to.",
    /** In the player, at the end of the voices of the set in use. */
    more: "More voices",
    moreAbout: "Other sets, that read in another way.",
    levels,
    /** Of the set in use. */
    reads: (voice: string) => `${voice} reads. The other voices of this set are under Voice, above.`,
    hearIts: (voices: number) => `Hear its ${voices} voices`,
    /** Of a level that cannot tell when each word is said. */
    noMarks: "The word that is being said is not marked.",
    sample: (level: LevelId) => `Play a sample of the ${levels[level].name} set`,
    stopSample: (level: LevelId) => `Stop the sample of the ${levels[level].name} set`,
    sampleOf: (voice: string, level: LevelId) => `Play a sample of ${voice}, in ${levels[level].name}`,
    stopSampleOf: (voice: string, level: LevelId) =>
      `Stop the sample of ${voice}, in ${levels[level].name}`,

    /** Whether this computer speaks it as fast as somebody listens. */
    keepsUp: ({ normal, double, measured }: NonNullable<Level["keepsUp"]>): string => {
      if (normal === "not") {
        return `This computer is ${measured ? "" : "probably "}too slow for it. The reading would stop again and again.`;
      }
      if (normal !== double) {
        const at2 = double === "not" ? "not at 2×" : "only just at 2×";
        return `This computer ${measured ? "keeps" : "should keep"} up with it at normal speed, but ${at2}.`;
      }
      if (normal === "just") {
        return measured
          ? "This computer only just keeps up with it. There may be a wait now and then."
          : "This computer may only just keep up with it. There could be a wait now and then.";
      }
      return `This computer ${measured ? "keeps" : "should keep"} up with it well, also at 2×.`;
    },
    /** The same of a set that needs a graphics card, before it has spoken here. */
    card: (card: NonNullable<Level["card"]>): string => {
      switch (card.fit) {
        case "looking":
          return "Looking at this computer’s graphics card…";
        case "well":
          return "Should run well on this computer’s graphics card.";
        case "perhaps":
          return "May be too slow on this computer’s graphics card. You can try.";
        case "no":
          break;
      }
      const needs = `Needs a graphics card with ${cardNeeds(card.needsMb)} of memory.`;
      switch (card.why) {
        case "no-card":
          return `${needs} This computer has none that it could use.`;
        case "too-little-memory":
          return `${needs} This computer’s has ${cardHas(card.hasMb ?? 0)}.`;
        case "cannot-start":
          return "Needs a graphics card, and this computer’s can’t be used just now. The other sets don’t need one.";
        case "older-system":
          return "Needs a newer version of macOS: 13.3 or later.";
      }
    },
    finding: "Finding out how fast this computer is…",
    estimate:
      "What is said of a set that is not in use is an estimate, from how fast this computer speaks now.",
    /** On the first run, while the voices are still on their way. */
    later: "There are other sets to be had, once the voices are here.",

    get: (bytes: number) => `Get it (${room(bytes)})`,
    getIt: (level: LevelId) => `Get ${levels[level].name}`,
    coming: (doneBytes: number, bytes: number, isNext: boolean) =>
      `On its way: ${partOf(doneBytes, bytes)}.${isNext ? " It is used as soon as it is here." : ""}`,
    comingName: (level: LevelId) => `Getting ${levels[level].name}`,
    stop: "Stop",
    stopIt: (level: LevelId) => `Stop getting ${levels[level].name}`,
    partly: (doneBytes: number, bytes: number) => `${partOf(doneBytes, bytes)} are here.`,
    carryOn: "Carry on",
    carryOnWith: (level: LevelId) => `Carry on getting ${levels[level].name}`,
    tryAgainWith: (level: LevelId) => `Try again to get ${levels[level].name}`,
    gettingReady: "Getting it ready…",
    /** Behind either of the two that say that voices are being got ready. */
    firstTime: "This first time it can take half a minute. After that it is a few seconds.",

    remove: "Remove",
    removeIt: (level: LevelId) => `Remove ${levels[level].name}`,
    removeQuestion: (level: LevelId) => `Remove ${levels[level].name} from this computer?`,
    removeNote: (bytes: number) =>
      `That gives back ${room(bytes)}. To use it again you would have to download it again.`,
    readsOnIn: (level: LevelId) => `Reading goes on in ${levels[level].name}.`,
    keep: "Keep it",

    /** In the player, when the reading had to stop and wait again and again. */
    behind: (level: LevelId) => `This computer doesn’t keep up with ${levels[level].name}.`,
    goBack: (level: LevelId) => `${level === "standard" ? "Go back" : "Change"} to ${levels[level].name}`,
    goingBack: (level: LevelId) =>
      `${level === "standard" ? "Going back" : "Changing"} to ${levels[level].name}…`,
    stay: (level: LevelId) => `Stay with ${levels[level].name}`,
    /** In the player, while somebody waits for voices that take a while to begin. */
    voicesGettingReady: "The voices are getting ready.",

    /** In the player, when the voices that were chosen cannot speak and the first set reads on. */
    standsIn: (level: LevelId, kind: Problem["kind"]): string => {
      const { name } = levels[level];
      const why = (): string => {
        switch (kind) {
          case "no-card":
            return `This computer’s graphics card can’t be found just now, and ${name} needs it.`;
          case "card-busy":
            return `Something else is using the graphics card, a game perhaps, and ${name} needs it.`;
          case "damaged":
            return `${name} was damaged, so it was thrown away. You can get it again in Settings.`;
          default:
            return `${name} stopped working on this computer’s graphics card.`;
        }
      };
      return `${why()} ${levels.standard.name} reads on.`;
    },
    tryNameAgain: (level: LevelId) => `Try ${levels[level].name} again`,
    gettingNameReady: (level: LevelId) => `Getting ${levels[level].name} ready…`,

    problem: (kind: Problem["kind"], bytes: number): string => {
      switch (kind) {
        case "offline":
        case "interrupted":
          return "It couldn’t be downloaded. Check that this computer is online.";
        case "no-space":
          return `There isn’t enough free space for it (${room(bytes)} needed).`;
        case "damaged":
          return "It was damaged, so it was thrown away. Try again, or tomorrow if that keeps happening.";
        case "no-card":
          return "This computer’s graphics card can’t be found just now. If it is in a dock or a box of its own, connect that. Then try again.";
        case "card-busy":
          return "Something else is using the graphics card, a game perhaps. Close that, and try again.";
        case "card-trouble":
          return "It doesn’t work on this computer’s graphics card just now. Restart the computer, and try again.";
        case "still-needed":
          return "Something is still to be saved as MP3 with these voices. Let that finish, or take it off the list under the library. Then this can be removed.";
        default:
          return "It couldn’t be made ready. The reading goes on as before.";
      }
    },
    announce: {
      inUse: (level: LevelId) => `${levels[level].name} is in use now`,
      removed: (level: LevelId) => `Removed: ${levels[level].name}`,
    },
  },

  /** A newer version of the app. */
  updates: {
    check: "Check for updates",
    looking: "Looking for a newer version…",
    newest: "You have the newest version.",
    fetching: (version: string, doneBytes: number, totalBytes: number | null) =>
      totalBytes === null
        ? `Read Aloud ${version} is on its way: ${megabytes(doneBytes)} MB so far`
        : `Read Aloud ${version} is on its way: ${megabytes(doneBytes)} of ${megabytes(totalBytes)} MB`,
    ready: (version: string) => `Read Aloud ${version} is ready.`,
    restart: "Restart to update",
    restarting: "Restarting…",
    /** Where the app does not replace itself. */
    out: (version: string) => `Read Aloud ${version} is out.`,
    stuck: (version: string) =>
      `Read Aloud ${version} couldn’t be put in the place of this version. Get it, and install it as you installed this one.`,
    get: "Get it",
    noBrowser: "The page couldn’t be opened. It is github.com/brann-dev/read-aloud/releases/latest",
    problem: (kind: Problem["kind"]): string => {
      switch (kind) {
        case "offline":
          return "The newest version couldn’t be looked up. Check that this computer is online.";
        case "interrupted":
          return "The newer version didn’t arrive whole. Check for updates to try again.";
        case "damaged":
          return "What arrived was not the right file, so it was thrown away. Try again tomorrow. This version goes on working.";
        case "no-space":
          return "There isn’t enough free space for the newer version. Free some, and check again.";
        default:
          return "Could not check just now. Try again later.";
      }
    },
  },

  /** At the computer: words that the person has said how to say. */
  ownWords: {
    title: "How words are said",
    lede: "When a name or a word is said wrong, write it here the way it sounds.",
    list: "Words you have written here",
    add: "Add a word",
    word: "Word or name",
    said: "Said like",
    how: "Write it the way it sounds, as you would for a friend: “win”. For a longer one, put hyphens between its parts and the loud part in capitals: “SUR-sha”.",
    /** Only where the word that is being written begins with one. */
    capital: "With a capital it counts only where it is written with one.",
    quoted: (said: string) => `“${said}”`,
    hear: "Hear it",
    hearWord: (word: string) => `Hear how ${word} is said`,
    stop: "Stop",
    stopWord: (word: string) => `Stop saying ${word}`,
    notYet: "It can be heard once the voices are ready.",
    save: "Save",
    change: "Change",
    changeWord: (word: string) => `Change ${word}`,
    remove: "Remove",
    removeWord: (word: string) => `Remove ${word}`,
    kept: (word: string, said: string) => `${word} is said “${said}” from now on.`,
    removed: (word: string) => `Removed: ${word}`,
  },

  /** At the computer: letting phones in. */
  phones: {
    title: "Listen on my phone",
    lede: "Open this library in your phone’s browser, and listen there. It stays between this computer and the phone.",
    turnOn: "Let phones listen",
    needs:
      "The phone has to be on the same Wi-Fi as this computer. While you listen, this computer has to stay on, with Read Aloud open.",
    letIn: "Let a phone in",
    steps: ["Point the phone’s camera at this picture.", "Open the link that it shows."],
    picture: "The picture to point a phone at",
    goodFor: "It is good for one phone, and for ten minutes.",
    addressIs: "The link leads to",
    addressNote: "A phone that was let in can go back there at any time.",
    /** Some systems ask once, in a window of their own, when the first phone comes. */
    windowsAsks: "If Windows asks whether other devices may reach Read Aloud, choose Allow.",
    macAsks: "If the Mac asks whether Read Aloud may accept incoming connections, choose Allow.",
    wasLetIn: (kind: Phone["kind"]) => `${phoneNames[kind]} was let in.`,
    anotherPhone: "Let another phone in",
    newPicture: "Show the picture",
    noPicture: "The picture is good for ten minutes, and then there is a new one.",
    noNetwork:
      "This computer is on no Wi-Fi or home network just now. When it is, the picture will be here.",
    failed: "Phones can’t be let in just now.",
    list: "Phones that can listen",
    names: phoneNames,
    since: (date: string) => `Let in on ${date}`,
    forget: "Forget",
    forgetName: (name: string, since: string) => `Forget ${name}, ${since}`,
    forgotten: (name: string) => `Forgotten: ${name}`,
  },

  /** At the computer: a document as files for a phone or a music player. */
  saving: {
    save: "Save as MP3",
    stopSaving: "Stop saving",
    title: (title: string) => `Save “${title}” as MP3`,
    looking: "Looking at the folder…",
    makes: ({ name, chapters }: SavingPlan): string =>
      chapters === 1
        ? `One file, “${name}”.`
        : `A folder “${name}” with ${chapters} files, one for each chapter.`,
    where: "Where",
    otherFolder: "Choose another folder",
    /** On the system's own window. */
    folderWindow: "Where to save it",
    voice: "Voice",
    atNormalSpeed: (voice: string) => `${voice}, at normal speed`,
    voiceNote: (level: LevelId) =>
      level === "standard"
        ? "The voice that is chosen in the player."
        : `The voice that is chosen in the player, of ${levels[level].name}.`,
    length: "Length",
    lengthAndRoom: (ms: number, bytes: number) => `${words.player.length(ms)}, about ${room(bytes)}`,
    takes: "Takes",
    takesAbout: (ms: number) => `About ${roughly(ms)}`,
    /** Even a slow computer speaks faster than it is listened to. */
    takesUnknown: (ms: number) =>
      ms < 10 * 60_000
        ? "A few minutes at most."
        : "You will see once it has begun. A long book takes hours.",
    meanwhile:
      "You can go on listening meanwhile. If you close Read Aloud, it carries on the next time you open it.",
    someThere: ({ there, chapters }: SavingPlan) =>
      `${there} of the ${chapters} files are there already. Only the others are made.`,
    allThere: ({ chapters }: SavingPlan) =>
      chapters === 1 ? "It is there already." : `All ${chapters} files are there already.`,
    /**
     * `voices` are the names of those who read what is there, without the one who reads now, and
     * `others` the sets they are from, without the one that is in use.
     */
    replaces: (files: number, voices: readonly string[], others: readonly LevelId[]): string => {
      const one = files === 1;
      // In the same voice and from the same set: words were changed under "How words are said", or a newer
      // version of the app says some of them better.
      if (voices.length === 0 && others.length === 0) {
        return one
          ? "One file that is there says some words in an older way. It is made again."
          : `${files} files that are there say some words in an older way. They are made again.`;
      }
      const from = (): string => `from ${both(others.map((level) => levels[level].name))}`;
      const what = `${one ? "is" : "are"} ${voices.length > 0 ? `read by ${both(voices)}` : from()}`;
      return one
        ? `The file that is there ${what}. It is replaced as soon as the new one is ready.`
        : `The ${files} files that are there ${what}. They are replaced as soon as the first new one is ready.`;
    },
    start: "Save",
    carryOn: "Carry on",
    replace: (files: number) => (files === 1 ? "Replace it" : "Replace them"),
    show: "Show in folder",

    /** At the foot of the library. */
    list: "Saving as MP3",
    chapter: ({ chapters }: Saving, chapter: number) =>
      chapters === 1 ? "Saving" : `Saving chapter ${chapter + 1} of ${chapters}`,
    left: (ms: number) => (ms < 60_000 ? "Less than a minute left" : `About ${roughly(ms)} left`),
    next: "Comes next",
    later: "Waits for its turn",
    waitsForVoices: "Waiting for the voices",
    begins: "Begins in a moment",
    stop: "Stop",
    stopIt: (title: string) => `Stop saving “${title}”`,
    carryOnWith: (title: string) => `Carry on saving “${title}”`,
    tryAgainWith: (title: string) => `Try again to save “${title}”`,
    otherFolderFor: (title: string) => `Choose another folder for “${title}”`,
    showIt: (title: string) => `Show “${title}” in its folder`,
    clear: (title: string) => `Take “${title}” off this list. The files stay.`,
    stopped: ({ done, chapters }: Saving): string =>
      done === 0 ? "Stopped. Nothing is saved yet." : `Stopped. ${done} of ${chapters} chapters are saved.`,
    finished: ({ chapters }: Saving, audioMs: number): string =>
      chapters === 1
        ? `Saved. ${words.player.length(audioMs)}`
        : `Saved. ${chapters} files, ${words.player.length(audioMs)}`,
    takeAlong: ({ chapters }: Saving) =>
      `Copy the ${chapters === 1 ? "file" : "folder"} to your phone or music player to take it along.`,
    /** Under the question whether to remove a document that is being saved. */
    removeNote: "Saving it as MP3 stops too. The chapters that are saved stay.",

    problem: (kind: Problem["kind"], name: string): string => {
      switch (kind) {
        case "no-space":
          return "There is no room left on that disk. The chapters that are whole are still there. Make some room, or choose another folder.";
        case "folder-gone":
          return "That folder can’t be reached. If it is on a stick or another disk, plug that in.";
        case "folder-locked":
          return "Nothing can be saved in that folder. Choose another one.";
        case "no-card":
        case "card-busy":
        case "card-trouble":
          return `These voices need the graphics card. ${words.quality.problem(kind, 0)}`;
        case "name-taken":
          return `There is something else ${name === "" ? "of that name" : `called “${name}”`} in that folder. It is left alone. Choose another folder, or give the book here another title first.`;
        default:
          return "It couldn’t be saved.";
      }
    },
    announce: {
      begun: (title: string) => `Saving as MP3: ${title}`,
      part: (title: string, quarters: number, leftMs: number | null): string => {
        const part = quarters === 1 ? "a quarter" : quarters === 2 ? "half" : "three quarters";
        const left = leftMs === null ? "" : ` ${words.saving.left(leftMs)}.`;
        return `${title}: ${part} of it is saved.${left}`;
      },
      saved: (title: string) => `Saved: ${title}`,
      stopped: (title: string) => `Stopped saving: ${title}`,
      failed: (title: string, why: string) => `${title}: ${why}`,
    },
  },

  /** On the phone, before it is let in, and when it is out again. */
  phone: {
    connecting: "Connecting to the computer…",
    notLetIn: {
      "old-code": {
        title: "This code has been used or is too old.",
        next: "Open Listen on my phone on the computer for a new one.",
      },
      unknown: {
        title: "This phone has to be let in first.",
        next: "Open Listen on my phone on the computer, and point this phone’s camera at the picture there.",
      },
      gone: {
        title: "The computer doesn’t answer.",
        next: "Check that Read Aloud is open on it, and that this phone is on the same Wi-Fi.",
      },
    },
  },

  /** What went wrong and what to do next. `totalBytes` is how much the voices need, if known. */
  problem: (kind: Problem["kind"], totalBytes: number | null): string => {
    switch (kind) {
      case "offline":
      case "interrupted":
        return "The voices couldn’t be downloaded. Check that this computer is online.";
      case "no-space":
        return totalBytes === null
          ? "There isn’t enough free space for the voices."
          : `There isn’t enough free space for the voices (${megabytes(totalBytes)} MB needed).`;
      case "damaged":
        return "The voices arrived damaged twice. Try again later.";
      case "no-speakers":
        return "No speakers or headphones were found.";
      case "library-newer":
        return "Your library was made by a newer version of Read Aloud. Install that version to see it.";
      case "library-damaged":
        return "Your library was damaged. It was put aside, and a new one was started.";
      case "unknown-file":
        return "This kind of file can’t be opened here. PDF, EPUB, Word, Markdown and text files can.";
      case "copy-protected":
        return "This book is copy-protected by the shop it came from, so it can’t be opened here.";
      case "password":
        return "This file asks for a password, so it can’t be opened here. Save a copy without one, and add that.";
      case "too-large":
        return "This is too large to be opened here. Add a smaller part of it, or copy the text and paste it instead.";
      case "pictures-only":
        return "This PDF is made of pictures of pages. Reading those isn’t possible yet.";
      case "no-article":
        return "No article was found on that page. You can copy the text there and paste it instead.";
      case "page-unreachable":
        return here === "phone"
          ? "That page couldn’t be reached. Check the link and that the computer is online."
          : "That page couldn’t be reached. Check the link and that this computer is online.";
      case "no-words":
        return "There are no words in this to read.";
      case "folder-gone":
      case "folder-locked":
      case "name-taken":
        return words.saving.problem(kind, "");
      case "still-needed":
      case "no-card":
      case "card-busy":
      case "card-trouble":
        return words.quality.problem(kind, 0);
      case "no-word":
        return "Write the word or the name first.";
      case "no-spelling":
        return "Write how it sounds with the letters a to z, such as “win”.";
      case "computer-gone":
        return "The computer doesn’t answer. Check that Read Aloud is open on it, and that this phone is on the same Wi-Fi.";
      case "needs-tap":
        return "This phone stopped here.";
      case "other":
        return "Something went wrong.";
    }
  },
} as const;
