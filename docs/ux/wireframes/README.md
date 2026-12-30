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

Saving as MP3, how words are said and choosing a voice quality came after the choice and are drawn in
desk only ([desk/save.html](desk/save.html), [desk/words.html](desk/words.html),
[desk/quality.html](desk/quality.html)).

## Which one the app is built in

**desk** (the owner, 2026-12-29, after trying the first milestone: with the library, the
text and the player's controls on one screen, nothing has to be found). The first
milestone was built in reading-room; its parts are kept and laid out anew. The screens
share one stylesheet of colours and sizes, so a direction is a layout, not different parts.

"Listen on my phone" and the rest of Settings were not drawn in any direction. In desk they open
from the foot of the library column.

The pages say "92 MB" for the voice download. The real figure is 99 MB. The four-word
descriptions of the voices were written before anyone had listened to them.
