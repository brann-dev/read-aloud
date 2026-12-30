# How words are said: what was measured

2026-12-30, by the sounds the voices are given (`readaloud sounds`), not by ear. Storyteller's voices are
given words and not sounds: [below](#storyteller). So are [Audiobook's and Characters'](#audiobook-and-characters).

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

## Storyteller

Phonon is handed a text in words, and what it makes of it can only be heard. A recogniser heard it
(2026-12-30): Parakeet for whole sentences, and for single words a network that writes down sounds
(`wav2vec2-lv-60-espeak-cv-ft`). Of Standard's voices, where it is known which way a word is said, the second
was right about 99 of 99 "read" and 124 of 129 others. Nobody has listened.

| | As Phonon says it by itself | As the app has it said |
| --- | --- | --- |
| Words that were heard wrong in thirty sentences of prose, by voice | 2 to 15 of 406 | 0 to 4 of 458 |
| "read" | 133 of 198 right | 197 of 198 |
| The other words that are said two ways | about 70% right | 462 of 516 (90%) |
| The 447 names and words of `corrections.txt`, in both accents | 559 of 894 right (63%) | about 71%; Standard's voices about 90% |
| A person's own spelling, in a sentence | 21 of 46 right as it is typed ("SHIV-awn") | 32 of 46 as one word in small letters ("shivawn") |

- **"We'll" and "you're"** came out wrong where they had a typographer's apostrophe: Phonon was taught with the
  plain one. That is most of the first row; the texts were not the same ones.
- **Eighty of the names** are written for it in other letters ("Neev" for Niamh; `respelled.txt`). They were
  found in one sentence, checked in a second and two more voices, and said right in 76 of 80 cases in a third
  sentence by two voices more. Always writing the sounds out would have made 192 worse that were right.
- **31 words that are said two ways** are written otherwise where they are said the rarer way. For the rest
  nothing that was tried was better than the word itself.

## Audiobook and Characters

They are given what Storyteller is given, letter for letter, and heard in the same way (2026-12-30, one voice of each:
George and Arthur). What was found for Phonon helps both, and nothing was made for them.

| | Audiobook, as written | Audiobook, as the app has it said | Characters, as written | Characters, as the app has it said |
| --- | --- | --- | --- | --- |
| "read" | 81 of 99 right | 98 | 91 of 99 | 99 |
| The other words that are said two ways | 416 of 516 | 464 | 445 of 516 | 461 |
| The names that are written in other letters for a British voice | | better in 21 of 36, worse in 7 | | better in 18 of 36, worse in 9 |

Worse in both: "Goethe", "Keynes", "Nicole", "Trollope".

**Straight quotation marks** are said by Ming now and then: `"Well," she said` was "Melon, she said" in all four voices,
in every try. With the marks that books are printed with it is "Well" again, in George's mouth nearly "Will"; 13 other
sentences with speech in them are right with either. So it is handed those (`feeding::said`).

**"Hear it"**, a word alone, was tried with ten spellings and four voices: most are said as they are written. Audiobook
says the letters of "WY-uht" one by one.
