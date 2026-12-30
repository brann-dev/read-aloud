import type { Backend } from "./types";

/** Whether these are the screens that the computer shows to a phone. */
export function isOnPhone(): boolean {
  return import.meta.env.PROD && !("__TAURI_INTERNALS__" in window);
}

/**
 * The part that does the work: Rust, inside the app's window; the computer over the house's
 * network, on a phone; made up, in a plain browser while the screens are worked on. Each is
 * loaded only when it is the one in use. `onLost` is told when the computer does not let this
 * phone in any more.
 */
export async function chooseBackend(onLost: () => void): Promise<Backend> {
  if ("__TAURI_INTERNALS__" in window) {
    const { createTauriBackend } = await import("./tauri");
    return createTauriBackend();
  }
  if (import.meta.env.PROD) {
    const { openOnPhone } = await import("../phone/open");
    return openOnPhone(onLost);
  }
  const [{ createFakeBackend, fakeOptions }, { speakOn }] = await Promise.all([
    import("./fake"),
    import("../words"),
  ]);
  const options = fakeOptions(window.location.search);
  if (options.phone) speakOn("phone");
  return createFakeBackend(options);
}
