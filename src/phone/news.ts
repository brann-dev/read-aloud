/** What the computer tells this phone without being asked. */
import { observable } from "../backend/observable";
import type { Library, Place, Setup, Unsubscribe } from "../backend/types";

/** How far somebody else has come in a document. `place` is null at its end. */
export type HeardElsewhere = { id: number; place: Place | null };

export type News = {
  onSetup: (listener: (setup: Setup) => void) => Unsubscribe;
  onLibrary: (listener: (library: Library) => void) => Unsubscribe;
  onHeard: (listener: (heard: HeardElsewhere) => void) => Unsubscribe;
  /** Some words are said otherwise than before. */
  onWords: (listener: () => void) => Unsubscribe;
  /** The voices speak in another quality than before. */
  onQuality: (listener: () => void) => Unsubscribe;
};

const AGAIN_AFTER_MS = 3000;

/**
 * Listens for as long as the page is open. A phone lets go of the connection when it sleeps;
 * whenever it is there again the computer begins with how everything stands, so nothing is
 * missed. When the browser has given up, `isWelcome` finds out whether to try again.
 */
export function createNews(
  isWelcome: () => Promise<boolean>,
  open: () => EventSource = () => new EventSource("/events"),
): News {
  const setup = observable<Setup | null>(null);
  const library = observable<Library | null>(null);
  const heard = observable<HeardElsewhere | null>(null);
  const words = signal();
  const quality = signal();

  function listen(): void {
    const source = open();
    const hear = <Told>(name: string, to: { set: (told: Told) => void }): void =>
      source.addEventListener(name, (event: MessageEvent<string>) =>
        to.set(JSON.parse(event.data) as Told),
      );
    hear<Setup>("setup", setup);
    hear<Library>("library", library);
    hear<HeardElsewhere>("heard", heard);
    source.addEventListener("words", words.give);
    source.addEventListener("quality", quality.give);
    source.addEventListener("error", () => {
      // After most errors the browser tries again by itself. This is for when it has given up.
      if (source.readyState !== source.CLOSED) return;
      void isWelcome().then((welcome) => welcome && setTimeout(listen, AGAIN_AFTER_MS));
    });
  }
  listen();

  const told =
    <Told>(of: { onChange: (listener: (told: Told | null) => void) => Unsubscribe }) =>
    (listener: (told: Told) => void): Unsubscribe =>
      of.onChange((now) => now !== null && listener(now));
  return {
    onSetup: told(setup),
    onLibrary: told(library),
    onHeard: told(heard),
    onWords: words.on,
    onQuality: quality.on,
  };
}

/** For what is only told to have happened. */
function signal() {
  const listeners = new Set<() => void>();
  return {
    give: (): void => listeners.forEach((listener) => listener()),
    on: (listener: () => void): Unsubscribe => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}
