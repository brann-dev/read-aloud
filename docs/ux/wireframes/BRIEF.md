# Brief for the wireframes

Every direction draws the same three flows from [../flows.md](../flows.md) with the same
content, so that they can be compared side by side. A direction is a layout and a look, not
a different product: the steps, the words on the buttons and the messages come from the flows.

## What to make

Static pages: HTML, one `style.css`, and only as much JavaScript as it takes to show a state
named in the address (`?state=NAME`) and a theme (`?theme=dark`, `?theme=light`; without it
the system's setting decides). Nothing is fetched from the internet: no web fonts, no CDN,
no images from elsewhere. System font stacks only.

| Page | States, each reachable by address |
| --- | --- |
| `first-run.html` | `welcome`, `voices` (download at 38 of 92 MB, one sample playing), `add`, `almost-ready` (player with the download at 80 of 92 MB), `no-internet` |
| `add.html` | `library`, `sheet` (the add sheet open on Paste text, with text in it), `link` (the sheet on Paste a link), `reading-in` (new item at the top, "Reading it in…"), `drop` (a file held over the window), `errors` (the library with the scanned PDF's message and the link with no article) |
| `player.html` | `playing` (a sentence and a word marked, prepared audio ahead of the playhead), `catching-up`, `voice` (the voice picker open), `sleep` (the sleep timer open), `finished` |
| `index.html` | links to every state, in both themes |

Screenshots of every state go into `shots/`, named `PAGE-STATE-THEME-SIZE.png`:
all states at 1280×800 in light, the same in dark for `first-run voices`, `add library`,
`add errors`, `player playing` and `player catching-up`, and at 390×844 (a phone) for
`first-run voices`, `add library`, `player playing` and `player voice`, light and dark.

## The content, the same in every direction

The app is called **Read Aloud** (a working title).

Voices, in this order, the first preselected:

| Name | How it sounds |
| --- | --- |
| Heart | Warm, unhurried, American |
| Emma | Calm, clear, British |
| Michael | Steady, low, American |
| Bella | Bright, lively, American |
| George | Measured, a storyteller, British |
| Nicole | Soft, close, quiet |

The library, newest first:

| Title | From | Length | Where the listener is |
| --- | --- | --- | --- |
| The Lighthouse Keeper's Notebook | Pasted text | 6 min | 2 min left |
| How to Sharpen a Chef's Knife | seriouseats.com | 11 min | not started |
| Middlemarch | EPUB, George Eliot | 31 h 20 min | Chapter 4 of 86 |
| Tenancy agreement 2026 | PDF | 24 min | finished |
| Notes for Saturday | Word | 3 min | not started |

For `reading-in`: "Three Men in a Boat" (EPUB, Jerome K. Jerome) at the top, being read in.
For `errors`: "Scan0003" (PDF) with the pictures-of-pages message, and
"https://example.com/account/login" with the no-article message.

The text in the player is "The Lighthouse Keeper's Notebook":

> The lighthouse at the end of the bay had not been lit for forty years, but the town still
> set its clocks by it. Every evening at six, somebody would look up at the dark lantern room
> and say that it was nearly time for supper. Nobody remembered who had started the habit.
>
> When the harbour board finally voted to sell the tower, in the spring of 1987, the price
> they asked was 12,500 pounds, which was more than most people in the town earned in a year
> and less than the roof alone would cost to mend. A retired schoolteacher bought it. She had
> never been inside, and she told the newspaper that she did not intend to live there. What
> she wanted, she said, was to climb the stairs once a week and see whether the sea looked
> any different from the top.
>
> It did, of course. From the gallery you could see the weather coming an hour before it
> arrived, and the fishing boats looked like something a child had left on a blue carpet. She
> began to keep a notebook: the colour of the water, the direction of the wind, the number of
> gulls on the rail. After three years she had filled nineteen of them, and the town, which
> had laughed at first, had started to ask her whether it would rain on Saturday. She was
> right more often than the radio.

In `playing` the voice is in the second paragraph, at "A retired schoolteacher bought it.",
on the word "schoolteacher"; 2:10 gone, 3 min 50 left; audio is ready up to the end of the
second paragraph.

## What it must be

- For people who do not think about software: parents, grandparents, friends. Calm, plain,
  nothing to learn. One obvious thing to press on every screen.
- A look that someone chose: its own typography, spacing and colour, in light and in dark.
  Not an admin dashboard, not a component library's defaults, no gradients for their own sake.
- Readable for an hour: the player's text is set like a book or a good article.
- Accessible: text contrast of at least 4.5:1, a focus ring that can be seen, targets of at
  least 44 px on the phone size, nothing said by colour alone, `lang`, landmarks, labels and
  `aria-pressed`/`aria-current` where a real page would have them. Respect
  `prefers-reduced-motion`.
- Honest at both sizes: 1280×800 and 390×844 are both real uses (the phone gets the same
  pages over the home network).
