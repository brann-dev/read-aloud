import type { Backend } from "./types";

/**
 * The part that does the work: Rust, inside the app's window; made up, in a plain browser.
 * Each is loaded only when it is the one in use.
 */
export async function chooseBackend(): Promise<Backend> {
  if ("__TAURI_INTERNALS__" in window) {
    const { createTauriBackend } = await import("./tauri");
    return createTauriBackend();
  }
  const { createFakeBackend, fakeOptions } = await import("./fake");
  return createFakeBackend(fakeOptions(window.location.search));
}
