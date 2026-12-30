/** The app on a phone: let in first, then as at the computer, with a player of its own. */
import type { Backend } from "../backend/types";
import { words } from "../words";
import { createLine } from "./ask";
import { createPhoneBackend } from "./backend";
import { createNews } from "./news";
import { comeIn } from "./pairing";

/** Rejects with `NotLetInError`. `onLost` is told when this phone is forgotten later on. */
export async function openOnPhone(onLost: () => void): Promise<Backend> {
  await comeIn();
  const sound = new Audio();
  let isOut = false;
  const line = createLine(() => {
    isOut = true;
    sound.pause();
    onLost();
  });
  // Whether it is this phone that is not wanted, or the computer that is not there, only an
  // answer to a question can tell.
  const isWelcome = (): Promise<boolean> =>
    line.ask("setup").then(
      () => true,
      () => !isOut,
    );
  return createPhoneBackend({ line, news: createNews(isWelcome), sound, appName: words.appName });
}
