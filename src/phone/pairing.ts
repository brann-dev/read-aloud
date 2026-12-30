/** Being let in by the computer, with the code from its screen. */
import type { Phone } from "../backend/types";

/** What stands in the address before the code (`src-tauri/src/phones/code.rs`). */
const MARK = "#pair=";

/** Why the computer does not answer this phone. */
export type Refusal =
  /** The code has been used, or is too old. */
  | "old-code"
  /** It came without a code, and has never been let in, or was forgotten since. */
  | "unknown"
  /** Nobody answers at that address. */
  | "gone";

export class NotLetInError extends Error {
  readonly why: Refusal;

  constructor(why: Refusal) {
    super(`this phone was not let in: ${why}`);
    this.why = why;
  }
}

/**
 * Lets this phone in, if it is not in already. The code is good once, so it is taken out of the
 * address: the page may be opened again, or its address passed on.
 */
export async function comeIn(
  page: Pick<Window, "location" | "history"> = window,
  send: typeof fetch = (...what) => fetch(...what),
  device: Device = navigator,
): Promise<void> {
  const { location, history } = page;
  const code = location.hash.startsWith(MARK) ? location.hash.slice(MARK.length) : null;
  if (code !== null) history.replaceState(null, "", location.pathname);

  // A phone that has been let in before does not use up a code, and is not listed twice.
  const known = await post(send, "/api/setup", {});
  if (known.ok) return;
  if (known.status !== 401) throw new NotLetInError("gone");
  if (code === null) throw new NotLetInError("unknown");
  const answer = await post(send, "/pair", { code, kind: kindOf(device) });
  if (!answer.ok) throw new NotLetInError("old-code");
}

async function post(send: typeof fetch, to: string, sent: object): Promise<Response> {
  try {
    return await send(to, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(sent),
    });
  } catch {
    throw new NotLetInError("gone");
  }
}

export type Device = Pick<Navigator, "userAgent" | "maxTouchPoints">;

/** What this is, for the list on the computer. */
export function kindOf({ userAgent, maxTouchPoints }: Device): Phone["kind"] {
  if (userAgent.includes("iPhone")) return "iphone";
  // An iPad says that it is a Mac. No Mac can be touched.
  if (userAgent.includes("iPad") || (userAgent.includes("Macintosh") && maxTouchPoints > 1)) return "ipad";
  return userAgent.includes("Android") ? "android" : "other";
}
