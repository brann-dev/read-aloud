export type Pasted = { way: "link"; link: string } | { way: "text"; text: string };

/** What is on the clipboard, as something to add. Null when there is nothing to read in it. */
export function whatIsPasted(text: string): Pasted | null {
  const trimmed = text.trim();
  if (trimmed === "") return null;
  // Only what says itself that it is an address: "example.com" may be the text somebody means.
  if (/^(https?:\/\/|www\.)\S+$/i.test(trimmed)) return { way: "link", link: trimmed };
  return { way: "text", text };
}

/** A whole address, from what somebody typed or pasted into the field for one. Null for none. */
export function toAddress(typed: string): string | null {
  const trimmed = typed.trim();
  if (trimmed === "" || /\s/.test(trimmed)) return null;
  const whole = /^[a-z][a-z0-9+.-]*:\/\//i.test(trimmed) ? trimmed : `https://${trimmed}`;
  const address = parse(whole);
  if (address === null) return null;
  const { protocol, hostname } = address;
  // "hello" would parse too, as a computer of that name.
  const isSite = hostname.includes(".") && !hostname.endsWith(".");
  return isSite && (protocol === "http:" || protocol === "https:") ? whole : null;
}

/** `URL.canParse` is younger than some of the browsers this runs in. */
function parse(address: string): URL | null {
  try {
    return new URL(address);
  } catch {
    return null;
  }
}
