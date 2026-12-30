# How words are said: what was measured

2026-12-30, by the sounds the voices are given (`readaloud sounds`), not by ear.

**Words that are written one way and said two ways** ("I read it now", "I read it then"). Two sets
of sentences, written for this: some 60 words, `read` with the most. The rules were made with the
first set in view; the second was counted before anybody looked at what was wrong in it.

| Right, in the American and in the British accent alike | Before (0.1.0) | Now |
| --- | --- | --- |
| The first set, `crates/core/tests/said_two_ways.txt` | 345 of 437 (79%) | 437 |
| The second, `said_two_ways_unseen.txt` | 134 of 178 (75%) | 173 at the first count (97%); 177 since those five were looked at |

- **What was wrong with "read":** nearly every present was said as the past ("If you read this",
  "Most people read"), and a question about the past as the present ("Have you read it yet?"). The
  dictionary has one way for both tenses, so what stands around the word has to decide.
- **Where nothing decides**, what is most often right in books and articles is said (fifteen books
  and some articles were read through for it, two million words): `I`, `we` and `they read` as in
  the past; `you`, `people` and other plurals `read` as in the present; a `bow` for arrows and
  ribbons; `bass` the music; `lead` with an article the one that leads and without one the metal;
  `tear` the wept one; `row` the line; `bases` as of `base`; `axes` the tools.
- **Still wrong** in the second set: "Steps cut into the rock *wind* down to the harbour."
- **A third set, by another hand** and never seen while the rules were made (34 sentences, 47 such
  words): 44 right, all 19 of `read` among them. Wrong: a `row` that is a quarrel, `does` that are
  deer, and "left her *content*".

**Names and words no dictionary has.** Of 1,012 common given names some 520 are in none and
are guessed; many guesses were wrong (Sean as "seen", Hugh as "hug"). `corrections.txt` has 447
names, places and words that were wrong and have one way to be said. A test holds that each entry
is needed.

**What is written short** came out as nonsense: "St." as "stector", "Mt." as "etstiz", "5km" as
"five", Louis XIV by its letters. `short.rs` says in full what its neighbours make certain. In the
same books and articles that was 1,369 places, 807 of them Roman numerals and 229 "St."; read
through, all but a handful were right.

**Two things that left words out:** a word with an accent on it (café, Zoë) was not said at all,
and a line break inside a sentence made one word of two.

**The marking on the screen** goes by the same tokens: words that a rule, a correction or the
person's own list touches keep their place and their time (tests, and a look at the app).

The samples of the voices said "when I red to you" until now, and were made again.
