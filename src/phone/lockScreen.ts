/** What the phone shows of the reading while its screen is off, and the buttons there. */
import type { Player } from "./player";

/**
 * Back and forward are for paragraphs. An iPhone has no way to go to a time from there, so
 * none is offered. Nothing of this is needed for playing: a phone that has it not is left as
 * it is.
 */
export function showOnLockScreen(
  player: Player,
  speed: () => number,
  appName: string,
  session: MediaSession | undefined = navigator.mediaSession,
): void {
  if (session === undefined) return;

  const buttons: [MediaSessionAction, () => void][] = [
    ["play", () => player.play()],
    ["pause", () => player.pause()],
    ["previoustrack", () => player.step("back")],
    ["nexttrack", () => player.step("forward")],
  ];
  for (const [button, press] of buttons) {
    try {
      session.setActionHandler(button, press);
    } catch {
      // An older phone does not know every button.
    }
  }

  let title: string | null = null;
  player.reading.onChange((reading) => {
    if (reading === null) {
      session.metadata = null;
      session.playbackState = "none";
    } else if (reading.title !== title) {
      session.metadata = new MediaMetadata({ title: reading.title, artist: appName });
    }
    title = reading?.title ?? null;
  });
  player.playback.onChange((playback) => {
    const { state } = playback;
    if (player.reading.get() === null) return;
    session.playbackState = state === "playing" || state === "preparing" ? "playing" : "paused";
    if (state !== "playing" && state !== "paused") return;
    // Without this it would show the length of each piece, and begin again every few seconds.
    const { beforeMs, wholeMs } = player.whereabouts();
    const [duration, position] = [wholeMs, beforeMs].map((ms) => ms / 1000 / speed());
    if (duration === undefined || position === undefined || duration <= 0) return;
    try {
      session.setPositionState({ duration, position: Math.min(position, duration), playbackRate: 1 });
    } catch {
      // It is only shown.
    }
  });
}
