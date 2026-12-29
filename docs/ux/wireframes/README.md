# Wireframes

Three directions for the same three flows ([../flows.md](../flows.md)): first run, add,
player. Each folder is static HTML that opens from the file system (`index.html` links to
every state, light and dark), with screenshots in `shots/` at 1280×800 and 390×844.
[BRIEF.md](BRIEF.md) is what all three were drawn from.

| Direction | The idea | Best at | Weakest at |
| --- | --- | --- | --- |
| [reading-room](reading-room/) | The text is the screen: one column, one slim row of controls, at most one filled button per screen. | Following along; little to learn; the same layout on a phone. | Quiet to the point of hiding things: speed, voice and sleep are underlined words. The library is text only. |
| [tape-deck](tape-deck/) | Paper above, a black deck below with one yellow key that is always in the same place. The sentence being spoken is large. | One obvious thing to press; readable from across a table; identical on phone and desktop. | Following along and skimming: the whole text is one press away, not in view. Covers show five or six items. |
| [desk](desk/) | Library at the side, the page in the middle, the player along the foot. | Doing two things at once; a long library; the layout is learned once. | Shows the most at once; "open" and "playing" can be two different documents. |

## Which one the app is built in

The first milestone (paste text, hear it) is built in **reading-room**, with one change
taken from the other two: speed, voice, sleep and text size are labelled buttons, not
underlined words. That is the maintainer's call to confirm or change. The screens share
one stylesheet of colours and sizes, so moving to another direction is a change of layout,
not of the parts underneath.

The pages say "92 MB" for the voice download. The real figure is 99 MB. The four-word
descriptions of the voices were written before anyone had listened to them.
