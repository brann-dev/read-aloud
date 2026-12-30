const LONGEST = 60;

/**
 * What a pasted text is called until somebody says otherwise: its first line, without the
 * full stop it may end in, and cut between two words where it is too long for a title.
 */
export function firstLine(text: string): string {
  const [line = ""] = text.trim().split("\n");
  const tidy = line.replace(/\s+/g, " ").trim();
  if (tidy.length <= LONGEST) return tidy.replace(/[.:,;]+$/, "");
  const cut = tidy.slice(0, LONGEST);
  const space = cut.lastIndexOf(" ");
  return `${space > 0 ? cut.slice(0, space) : cut}…`;
}
