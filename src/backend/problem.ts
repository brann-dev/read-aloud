import type { Problem } from "./types";

const KINDS: ReadonlySet<string> = new Set<Problem["kind"]>([
  "offline",
  "interrupted",
  "no-space",
  "damaged",
  "no-speakers",
  "library-newer",
  "library-damaged",
  "unknown-file",
  "copy-protected",
  "password",
  "too-large",
  "pictures-only",
  "no-article",
  "page-unreachable",
  "no-words",
  "folder-gone",
  "folder-locked",
  "name-taken",
  "still-needed",
  "no-card",
  "card-busy",
  "card-trouble",
  "no-word",
  "no-spelling",
  "computer-gone",
  "needs-tap",
  "other",
]);

export function isProblem(value: unknown): value is Problem {
  return (
    typeof value === "object" &&
    value !== null &&
    "kind" in value &&
    typeof value.kind === "string" &&
    KINDS.has(value.kind) &&
    "detail" in value &&
    typeof value.detail === "string"
  );
}

/**
 * What a refused command threw, as a `Problem`. The contract does not say what a command
 * rejects with: a `Problem` is taken as it is, and anything else becomes "other".
 */
export function toProblem(error: unknown): Problem {
  if (isProblem(error)) return error;
  if (error instanceof Error) return { kind: "other", detail: error.message };
  if (typeof error === "string") return { kind: "other", detail: error };
  // `stringify` gives undefined for undefined, whatever its type says.
  return { kind: "other", detail: JSON.stringify(error) ?? String(error) };
}
