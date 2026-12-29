import type { Entry } from "../backend/types";

export type FailedEntry = Extract<Entry, { state: "failed" }>;

/** What a person can do about something that could not be read in, besides removing it. */
export type WayOn = "retry" | "paste";

export function waysOn({ kind, problem }: FailedEntry): WayOn[] {
  switch (problem.kind) {
    case "page-unreachable":
      return ["retry"];
    case "no-article":
      return ["paste"];
    case "other":
      // Only a link can be tried again: a file is not kept.
      return kind === "web" ? ["retry"] : [];
    default:
      return [];
  }
}
