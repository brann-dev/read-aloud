/**
 * The backend on a phone. The library is the computer's: it is asked, and says what changes.
 * What is playing is this phone's own (`player.ts`), and so are its voice and its speed.
 */
import type {
  Backend,
  Document,
  Entry,
  Library,
  Setup,
  Speed,
  Voice,
} from "../backend/types";
import type { Line } from "./ask";
import { showOnLockScreen } from "./lockScreen";
import type { HeardElsewhere, News } from "./news";
import type { Piece, Times } from "./pieces";
import { createPlayer } from "./player";
import type { AudioElement } from "./player";
import { chosenSpeed, chosenVoice, toSpeed } from "./remembered";

type Parts = {
  line: Line;
  news: News;
  sound: AudioElement;
  appName: string;
  lockScreen?: MediaSession;
};

export async function createPhoneBackend(parts: Parts): Promise<Backend> {
  const { line, news, sound, appName, lockScreen } = parts;
  const { ask, sendFile } = line;
  // Until something is chosen here it is as on the computer.
  let voice = chosenVoice.read() || (await ask<string>("voice"));
  let speed = toSpeed(chosenSpeed.read()) ?? (await ask<Speed>("speed"));

  const player = createPlayer(sound, {
    open: (id) => ask<Document>("open", { id }),
    pieces: (id) => ask<Piece[]>("pieces", { id, voice, speed }),
    times: (piece) => ask<Times>("piece", { piece }),
    heard: async (heard) => void (await ask<null>("heard", heard satisfies HeardElsewhere)),
  });
  showOnLockScreen(player, () => speed, appName, lockScreen);
  // The first tap, whatever is tapped: what comes of it may only play after an answer.
  document.addEventListener("click", player.unlock, { capture: true, once: true });
  const library = (): Promise<Library> => ask<Library>("library");

  news.onHeard(player.follow);
  // It comes first whenever the line is there again. What was heard meanwhile was not told.
  news.onSetup(() => {
    const id = player.reading.get()?.id;
    if (id === undefined) return;
    ask<Document>("view", { id }).then(
      ({ chapter, sentence }) => {
        // One that has been heard to its end begins at its beginning, and is not moved there.
        const isStart = chapter === 0 && sentence === 0;
        if (isStart && player.playback.get().state === "finished") return;
        player.follow({ id, place: { chapter, sentence } });
      },
      () => undefined,
    );
  });
  // The quality of the voices is chosen at the computer. What is played goes on in the other one.
  let quality: string | null = null;
  news.onQuality((now) => {
    if (quality !== null && now !== quality) player.takeNewPieces();
    quality = now;
  });
  news.onLibrary((told) => {
    const id = player.reading.get()?.id;
    if (id === undefined) return;
    const entry = told.entries.find((one) => one.id === id);
    if (entry !== undefined) return player.rename(id, entry.title);
    // It was removed at the computer, or this is an old message that has overtaken an answer:
    // the two come by different ways.
    library().then(
      ({ entries }) => entries.every((one) => one.id !== id) && player.close(id),
      () => undefined,
    );
  });

  return {
    setup: () => ask<Setup>("setup"),
    startSetup: async () => void (await ask<null>("start_setup")),
    onSetup: news.onSetup,

    voices: () => ask<Voice[]>("voices"),
    voice: async () => voice,
    setVoice: async (id) => {
      if (id === voice) return;
      voice = id;
      chosenVoice.write(id);
      player.speakAnew();
    },
    sample: player.playSample,
    stopSample: async () => player.stopSample(),
    onSample: player.sample.onChange,
    speed: async () => speed,
    setSpeed: async (chosen) => {
      if (chosen === speed) return;
      speed = chosen;
      chosenSpeed.write(`${chosen}`);
      player.speakAnew();
    },

    library,
    onLibrary: news.onLibrary,
    addText: (text, title) => ask<Entry>("add_text", title === undefined ? { text } : { text, title }),
    addStory: () => ask<Entry>("add_story"),
    addFile: (name, bytes) => sendFile<Entry>(name, bytes),
    addLink: (url) => ask<Entry>("add_link", { url }),
    retry: (id) => ask<Entry>("retry", { id }),
    rename: async (id, title) => {
      await ask<null>("rename", { id, title });
      if (title.trim() !== "") player.rename(id, title.trim());
    },
    remove: async (id) => {
      await ask<null>("remove", { id });
      player.close(id);
    },

    open: player.open,
    view: (id, chapter) => ask<Document>("view", chapter === undefined ? { id } : { id, chapter }),
    reading: async () => player.reading.get(),
    onReading: player.reading.onChange,

    play: async (place) => player.play(place),
    pause: async () => player.pause(),
    playback: async () => player.playback.get(),
    onPlayback: player.playback.onChange,

    sleepTimer: async () => player.sleepTimer.get(),
    setSleepTimer: async (choice) => player.setSleepTimer(choice),
    onSleepTimer: player.sleepTimer.onChange,

    phones: null,
    saver: null,
    updates: null,
    quality: null,

    licences: () => ask<string>("licences"),
  };
}
