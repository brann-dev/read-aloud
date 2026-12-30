/**
 * The library the wireframes show (docs/ux/wireframes/BRIEF.md), for looking at the screens
 * beside them: five things, each at another place, with the lengths they have there.
 */
import type { Kept } from "./fakeLibrary";
import { splitText } from "./fakeText";
import type { Problem, Sentence } from "./types";

/**
 * As `?fake=` names them: the five; with one more that never stops being read in; with two
 * that failed; and with a library that was damaged.
 */
export const DESK_STATES = ["desk", "desk-reading-in", "desk-errors", "desk-damaged"] as const;
export type DeskState = (typeof DESK_STATES)[number];

const LIGHTHOUSE = `The Lighthouse Keeper’s Notebook

The lighthouse at the end of the bay had not been lit for forty years, but the town still set its clocks by it. Every evening at six, somebody would look up at the dark lantern room and say that it was nearly time for supper. Nobody remembered who had started the habit.

When the harbour board finally voted to sell the tower, in the spring of 1987, the price they asked was 12,500 pounds, which was more than most people in the town earned in a year and less than the roof alone would cost to mend. A retired schoolteacher bought it. She had never been inside, and she told the newspaper that she did not intend to live there. What she wanted, she said, was to climb the stairs once a week and see whether the sea looked any different from the top.

It did, of course. From the gallery you could see the weather coming an hour before it arrived, and the fishing boats looked like something a child had left on a blue carpet. She began to keep a notebook: the colour of the water, the direction of the wind, the number of gulls on the rail. After three years she had filled nineteen of them, and the town, which had laughed at first, had started to ask her whether it would rain on Saturday. She was right more often than the radio.`;
/** "A retired schoolteacher bought it." The title is the first sentence. */
const AT_THE_SCHOOLTEACHER = 5;

const KNIFE = `How to Sharpen a Chef’s Knife

A dull knife slips, and a knife that slips is the one that cuts you. Ten minutes with a stone every few months is all it takes.

What you need

A stone with a coarse side and a fine one, a bowl of water, and a cloth to keep the stone from sliding about.

On the stone

Soak the stone until no more bubbles rise. Hold the blade at the angle of two stacked coins, and draw it across as if you were slicing a thin layer off the stone.

Do the same number of strokes on either side. When a small ridge can be felt along the whole edge, turn the stone over.

Is it sharp?

Cut a tomato. A sharp knife goes in under its own weight.`;
const KNIFE_HEADINGS = [0, 2, 4, 7];

const TENANCY = `Tenancy agreement 2026

This agreement is made between the landlord and the tenant.

The rent

The rent is due on the first day of each month.

The house and the garden

The tenant keeps the garden in the state it was found in. The landlord mends the roof.`;
const TENANCY_HEADINGS = [0, 2, 4];

const SATURDAY = `Notes for Saturday

Bring the folding table. Ask Ruth about the chairs.

The hall is ours from ten, and we have to be out by four.`;

const BOOK = `“Sir James seems determined to do everything you wish,” said Celia, as they were driving home from an inspection of the new building-site.

“He is a good creature, and more sensible than any one would imagine,” said Dorothea, inconsiderately.

“You mean that he appears silly.”

“No, no,” said Dorothea, recollecting herself, and laying her hand on her sister’s a moment, “but he does not talk equally well on all subjects.”

“I should think none but disagreeable people do,” said Celia, in her usual purring way. “They must be very dreadful to live with. Only think! at breakfast, and always.”`;

/** In the order they are added: the last one is the newest. */
export function deskShelf(state: DeskState): (Partial<Kept> & Pick<Kept, "title" | "kind">)[] {
  let minutesAgo = 100;
  const added = (): { addedAt: number } => ({ addedAt: Date.now() - (minutesAgo -= 10) * 60_000 });
  const whole = (text: string, minutes: number, headings: number[] = []) => [
    { title: null, sentences: lasting(minutes, text), headings },
  ];
  const failed = (kind: Problem["kind"]): Problem => ({ kind, detail: "made up" });

  // Of uneven length, as chapters are, and 31 h 20 min together.
  const uneven = Array.from({ length: 86 }, (_, chapter) => 1 + 0.5 * Math.sin(chapter * chapter));
  const inMinutes = (31 * 60 + 20) / uneven.reduce((total, one) => total + one, 0);

  const five: ReturnType<typeof deskShelf> = [
    { title: "Notes for Saturday", kind: "word", chapters: whole(SATURDAY, 3), ...added() },
    {
      title: "Tenancy agreement 2026",
      kind: "pdf",
      chapters: whole(TENANCY, 24, TENANCY_HEADINGS),
      finished: true,
      ...added(),
    },
    {
      title: "Middlemarch",
      kind: "epub",
      author: "George Eliot",
      chapters: uneven.flatMap((share) => whole(BOOK, share * inMinutes)),
      place: { chapter: 3, sentence: 0 },
      ...added(),
    },
    {
      title: "How to Sharpen a Chef’s Knife",
      kind: "web",
      source: "seriouseats.com",
      chapters: whole(KNIFE, 11, KNIFE_HEADINGS),
      ...added(),
    },
    {
      title: "The Lighthouse Keeper’s Notebook",
      kind: "pasted",
      chapters: whole(LIGHTHOUSE, 6),
      place: { chapter: 0, sentence: AT_THE_SCHOOLTEACHER },
      opened: true,
      ...added(),
    },
  ];
  if (state === "desk-reading-in") {
    const author = "Jerome K. Jerome";
    five.push({ title: "Three Men in a Boat", kind: "epub", author, state: "reading", ...added() });
  }
  if (state === "desk-errors") {
    const login = "https://example.com/account/login";
    five.push(
      { title: login, kind: "web", source: "example.com", state: failed("no-article"), ...added() },
      { title: "Scan0003", kind: "pdf", source: "Scan0003.pdf", state: failed("pictures-only"), ...added() },
    );
  }
  return five;
}

/** The sentences of a short text, with guesses that make it as long as it is said to be. */
function lasting(minutes: number, text: string): Sentence[] {
  const sentences = splitText(text);
  const whole = sentences.reduce((total, { estimatedMs }) => total + estimatedMs, 0);
  const longer = (minutes * 60_000) / whole;
  return sentences.map((one) => ({ ...one, estimatedMs: Math.round(one.estimatedMs * longer) }));
}
