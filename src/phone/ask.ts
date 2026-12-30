/** Asking the computer something, over the house's own network. */
import { isProblem } from "../backend/problem";
import type { Problem } from "../backend/types";

/**
 * As much as the computer takes in one file, and in a text as it is sent
 * (`src-tauri/src/phones/answers.rs`). More than that is refused here, before it is sent: the
 * computer closes the line on it, and what a browser then says is not always why.
 */
export const LARGEST_FILE_BYTES = 256 * 1024 * 1024;
export const LARGEST_TEXT_BYTES = 40 * 1024 * 1024;

const JSON_HEADERS = { "Content-Type": "application/json" };

/** Sends a command and gives its answer. One that is refused rejects with a `Problem`. */
export type Ask = <Answer>(command: string, sent?: object) => Promise<Answer>;

export type Line = {
  ask: Ask;
  sendFile: <Answer>(name: string, bytes: Uint8Array) => Promise<Answer>;
};

/** `onLost` is told when the computer does not know this phone, or not any more. */
export function createLine(onLost: () => void, send: typeof fetch = (...what) => fetch(...what)): Line {
  async function call<Answer>(command: string, init: RequestInit): Promise<Answer> {
    let answer: Response;
    try {
      answer = await send(`/api/${command}`, { method: "POST", ...init });
      if (answer.ok) return (await answer.json()) as Answer;
    } catch (error) {
      const why = error instanceof Error ? error.message : String(error);
      throw LARGE.has(command) ? await whyBrokenOff(command, why) : problem("computer-gone", why);
    }
    if (answer.status === 401) onLost();
    const said: unknown = await answer.json().catch(() => null);
    if (isProblem(said)) throw said;
    if (answer.status === 413) throw problem("too-large", `${command} was more than the computer takes`);
    throw problem("other", `${command} was answered with ${answer.status}`);
  }

  /**
   * Something large was not sent to its end. The computer may have refused it and closed the
   * line, and a browser that is still sending then may look for no answer. A small question
   * gets one: that this phone is not let in, or that the computer is there all the same.
   */
  async function whyBrokenOff(command: string, why: string): Promise<Problem> {
    let answer: Response;
    try {
      answer = await send("/api/setup", { method: "POST", headers: JSON_HEADERS, body: "{}" });
    } catch {
      return problem("computer-gone", why);
    }
    if (answer.status === 401) onLost();
    return problem("other", `${command} was broken off (${why}), and the computer is there (${answer.status})`);
  }

  return {
    ask: async (command, sent = {}) => {
      const body = JSON.stringify(sent);
      // No character is more than three bytes: most need not be counted.
      if (body.length * 3 > LARGEST_TEXT_BYTES) refuseLarger(new Blob([body]).size, LARGEST_TEXT_BYTES);
      return call(command, { headers: JSON_HEADERS, body });
    },
    sendFile: async (name, bytes) => {
      refuseLarger(bytes.length, LARGEST_FILE_BYTES);
      return call("add_file", {
        // A header can only hold ASCII.
        headers: { "Content-Type": "application/octet-stream", name: encodeURIComponent(name) },
        // Whatever memory the bytes are in, a request takes them.
        body: bytes as BufferSource,
      });
    },
  };
}

/** The commands that can take long to send. */
const LARGE: ReadonlySet<string> = new Set(["add_file", "add_text"]);

function refuseLarger(bytes: number, most: number): void {
  if (bytes > most) throw problem("too-large", `${bytes} bytes are more than the computer takes`);
}

export function problem(kind: Problem["kind"], detail: string): Problem {
  return { kind, detail };
}
