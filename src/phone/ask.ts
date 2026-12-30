/** Asking the computer something, over the house's own network. */
import { isProblem } from "../backend/problem";
import type { Problem } from "../backend/types";

/** As much as the computer takes in one file. A larger one is refused before it is sent. */
export const LARGEST_FILE_BYTES = 256 * 1024 * 1024;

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
      throw problem("computer-gone", error instanceof Error ? error.message : String(error));
    }
    if (answer.status === 401) onLost();
    const said: unknown = await answer.json().catch(() => null);
    if (isProblem(said)) throw said;
    if (answer.status === 413) throw problem("too-large", `${command} was more than the computer takes`);
    throw problem("other", `${command} was answered with ${answer.status}`);
  }

  return {
    ask: (command, sent = {}) =>
      call(command, {
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(sent),
      }),
    sendFile: async (name, bytes) => {
      if (bytes.length > LARGEST_FILE_BYTES) {
        throw problem("too-large", `${bytes.length} bytes are more than the computer takes`);
      }
      return call("add_file", {
        // A header can only hold ASCII.
        headers: { "Content-Type": "application/octet-stream", name: encodeURIComponent(name) },
        // Whatever memory the bytes are in, a request takes them.
        body: bytes as BufferSource,
      });
    },
  };
}

export function problem(kind: Problem["kind"], detail: string): Problem {
  return { kind, detail };
}
