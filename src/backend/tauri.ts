import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import { TAURI_EVENTS } from "./types";
import type {
  Backend,
  Document,
  Entry,
  Library,
  OwnWord,
  Phones,
  Playback,
  Quality,
  Reading,
  Saving,
  SavingPlan,
  Setup,
  SleepTimer,
  Speed,
  Unsubscribe,
  Updates,
  Voice,
} from "./types";

/** The Rust side of the desktop app, reached through Tauri. */
export function createTauriBackend(): Backend {
  let listening: Promise<unknown> = Promise.resolve();

  function subscribe<Payload>(event: string, listener: (payload: Payload) => void): Unsubscribe {
    let wanted = true;
    const registered = listen<Payload>(event, ({ payload }) => {
      if (wanted) listener(payload);
    });
    listening = Promise.all([listening, registered]);
    // A failure to listen is reported by `current` below. Without a handler here the
    // browser would report it a second time, as an unhandled rejection.
    listening.catch(() => undefined);
    return () => {
      wanted = false;
      registered.then(
        (stop) => stop(),
        () => undefined,
      );
    };
  }

  /** Asks for a state only once its listener is in place: a change in between would be missed. */
  async function current<State>(command: string): Promise<State> {
    await listening;
    return invoke<State>(command);
  }

  return {
    setup: () => current<Setup>("setup"),
    startSetup: () => invoke<void>("start_setup"),
    onSetup: (listener) => subscribe<Setup>(TAURI_EVENTS.setup, listener),

    voices: () => invoke<Voice[]>("voices"),
    voice: () => invoke<string>("voice"),
    setVoice: (id) => invoke<void>("set_voice", { id }),
    onVoices: (listener) => {
      // Which set was in use until then is not known here, and to look once more does no harm.
      let before: string | undefined;
      return subscribe<Quality>(TAURI_EVENTS.quality, ({ using }) => {
        if (using !== before) listener();
        before = using;
      });
    },
    sample: (id) => invoke<void>("sample", { id }),
    stopSample: () => invoke<void>("stop_sample"),
    onSample: (listener) => subscribe<string | null>(TAURI_EVENTS.sample, listener),
    speed: () => invoke<Speed>("speed"),
    setSpeed: (speed) => invoke<void>("set_speed", { speed }),

    library: () => current<Library>("library"),
    onLibrary: (listener) => subscribe<Library>(TAURI_EVENTS.library, listener),
    addText: (text, title) =>
      invoke<Entry>("add_text", title === undefined ? { text } : { text, title }),
    addStory: () => invoke<Entry>("add_story"),
    addFile: (name, bytes) =>
      invoke<Entry>("add_file", bytes, { headers: { name: encodeURIComponent(name) } }),
    addLink: (url) => invoke<Entry>("add_link", { url }),
    retry: (id) => invoke<Entry>("retry", { id }),
    rename: (id, title) => invoke<void>("rename", { id, title }),
    remove: (id) => invoke<void>("remove", { id }),

    open: (id) => invoke<Document>("open", { id }),
    view: (id, chapter) => invoke<Document>("view", chapter === undefined ? { id } : { id, chapter }),
    reading: () => current<Reading | null>("reading"),
    onReading: (listener) => subscribe<Reading | null>(TAURI_EVENTS.reading, listener),

    play: (place) => invoke<void>("play", place === undefined ? {} : { place }),
    pause: () => invoke<void>("pause"),
    playback: () => current<Playback>("playback"),
    onPlayback: (listener) => subscribe<Playback>(TAURI_EVENTS.playback, listener),

    sleepTimer: () => current<SleepTimer>("sleep_timer"),
    setSleepTimer: (choice) => invoke<void>("set_sleep_timer", { choice }),
    onSleepTimer: (listener) => subscribe<SleepTimer>(TAURI_EVENTS.sleepTimer, listener),

    phones: {
      state: () => current<Phones>("phones"),
      onChange: (listener) => subscribe<Phones>(TAURI_EVENTS.phones, listener),
      turn: (on) => invoke<void>("set_phones", { on }),
      newCode: () => invoke<void>("new_phone_code"),
      forget: (id) => invoke<void>("forget_phone", { id }),
    },

    saver: {
      state: () => current<Saving[]>("savings"),
      onChange: (listener) => subscribe<Saving[]>(TAURI_EVENTS.savings, listener),
      plan: (id) => invoke<SavingPlan>("saving_plan", { id }),
      chooseFolder: (title) => invoke<boolean>("choose_saving_folder", { title }),
      start: (id) => invoke<void>("start_saving", { id }),
      stop: (id) => invoke<void>("stop_saving", { id }),
      carryOn: (id) => invoke<void>("carry_on_saving", { id }),
      dismiss: (id) => invoke<void>("dismiss_saving", { id }),
      show: (id) => invoke<void>("show_saved", { id }),
      showPlanned: (id) => invoke<void>("show_planned", { id }),
    },
    updates: {
      state: () => current<Updates>("updates"),
      onChange: (listener) => subscribe<Updates>(TAURI_EVENTS.updates, listener),
      look: () => invoke<void>("look_for_update"),
      restart: () => invoke<void>("restart_to_update"),
      openPage: () => invoke<void>("open_update_page"),
    },
    quality: {
      state: () => current<Quality>("quality"),
      onChange: (listener) => subscribe<Quality>(TAURI_EVENTS.quality, listener),
      choose: (id) => invoke<void>("choose_quality", { id }),
      stop: (id) => invoke<void>("stop_quality", { id }),
      remove: (id) => invoke<void>("remove_quality", { id }),
      sample: (id, voice) =>
        voice === undefined
          ? invoke<void>("sample_quality", { id })
          : invoke<void>("sample_voice_of", { id, voice }),
      find: () => invoke<void>("try_quality"),
      stay: () => invoke<void>("stay_with_quality"),
    },

    ownWords: {
      state: () => current<OwnWord[]>("own_words"),
      onChange: (listener) => subscribe<OwnWord[]>(TAURI_EVENTS.ownWords, listener),
      set: ({ word, said }, before) =>
        invoke<void>("set_own_word", before === undefined ? { word, said } : { word, said, before }),
      forget: (word) => invoke<void>("forget_own_word", { word }),
      hear: (said) => invoke<void>("hear_spelled", { said }),
    },

    licences: () => invoke<string>("licences"),
  };
}
