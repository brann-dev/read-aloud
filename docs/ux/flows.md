# User flows

Seven flows are designed here: first run, adding something to listen to, the player, a new
version of the app, saving something as MP3, how words are said, and choosing between sets of voices. The
wireframes in [wireframes/](wireframes/) draw the first three of them in three directions, and the last
three in the one that was chosen, desk.

## Rules every screen follows

- **Words.** The app never says "model", "inference", "GPU", "synthesis", "cache" or shows a
  stack trace. It says "voice", "getting ready", "this computer". An error says what happened
  and what to do next, and offers the next step as a button.
- **Nothing blocks on a download.** The voice samples in the voice picker are recordings
  shipped inside the installer, so they play at once. The voice download (99 MB) runs
  behind the first-run screens.
- **Honest progress.** Wherever something takes time the screen says how far it is, in the
  unit a person cares about ("2 minutes of 14 ready", not a percentage of an unknown).
- **Keyboard first.** Every action has a key and a visible focus ring; the tab order follows
  the reading order. Space plays and pauses everywhere except inside a text field.
- **Screen readers.** Every control has a name and a state. The app does not announce the
  text it is speaking (the narration and the screen reader would talk over each other); it
  announces state changes: "Playing", "Paused", "Ready to play", "Added: TITLE".
- **Text size and contrast.** Text size has four steps, set in the player and remembered.
  Light and dark follow the system, with a high-contrast variant of each.

## 1. First run

Goal: from opening the app to hearing audio in under two minutes, with no decision that
needs knowledge.

| Step | The person sees | The person does | Behind the screen |
| --- | --- | --- | --- |
| 1. Welcome | The name, one line ("Listen to anything you'd rather not read."), one reassurance ("Everything stays on this computer.") and one button, **Get started**. Under it, small: "Sets up the voices first: 99 MB, about a minute." | Presses **Get started** | The voice download starts. It resumes by itself after an interruption. |
| 2. Pick a voice | Six voices as large rows or cards: a name, four words on how it sounds ("Warm, unhurried, American"), and a play button. One is preselected. A quiet line at the foot: "Getting the voices ready: 38 of 99 MB". | Plays samples, picks one, presses **Use this voice** | Samples are shipped recordings. The choice is saved; it can be changed in the player at any time. |
| 3. Add the first thing | "What would you like to hear?" A drop area ("Drop a file here"), **Choose a file**, **Paste text**, **Paste a link**, and a way out for the curious: **Try a short story** (a sample that ships with the app). | Drops a file, or picks one of the four | The document is read in. If the voices are still downloading, this goes on meanwhile. |
| 4. Player | The document's text with **Play** in focus. If the voices are not there yet: "Almost ready: 80 of 99 MB", and Play enables itself. | Presses Play (or Space) | The first sentence is spoken within a few seconds; the rest is prepared ahead of the listener. |

What can go wrong, and what the screen says:

| Situation | Message | Button |
| --- | --- | --- |
| No internet at step 1 or 2 | "The voices couldn't be downloaded. Check that this computer is online." | **Try again** |
| The download stops half way | Nothing. It carries on by itself; after three failed tries the message above appears. | |
| Not enough disk space | "There isn't enough free space for the voices (99 MB needed)." | **Try again** |
| The file is damaged after download | Nothing: it is fetched again once. Then: "The voices arrived damaged twice. Try again later." | **Try again** |

The first run happens once. After it the app opens on the library, or on the document that
was open last.

## 2. Add

Goal: any of the ways a person might think of works, and the thing is in the library the
moment they let go.

Ways in, all leading to the same result:

- **Drop** one or more files anywhere on the window. The whole window shows "Drop to add".
- **Add** in the library opens a small sheet with three choices: **Choose a file**,
  **Paste text**, **Paste a link**.
- **Paste** (Ctrl+V or Cmd+V) in the library, with text or a link on the clipboard, opens
  that sheet with the text or link already in it. Nothing is added without a press of **Add**.
- Opening a file with the app from the file manager.

| Step | The person sees | Behind the screen |
| --- | --- | --- |
| 1. Choose | The sheet. For pasted text: a large text field, and a title field filled in from the first line. For a link: one field, and **Add**. | |
| 2. Added | The sheet closes. The new item is at the top of the library with its title and "Reading it in…". One item opens in the player by itself; several stay in the library. | The text is taken out of the file or page, cleaned and split into chapters and sentences. |
| 3. Ready | The item shows its length ("14 min") and where it came from ("PDF", "nytimes.com"). | The first minutes are prepared, so Play starts at once. |

What can go wrong:

| Situation | Message on the item | Button |
| --- | --- | --- |
| A file type the app cannot read | "This kind of file can't be opened here. PDF, EPUB, Word, Markdown and text files can." | **Remove** |
| A copy-protected e-book | "This book is copy-protected by the shop it came from, so it can't be opened here." | **Remove** |
| A PDF that is pictures of pages | "This PDF is made of pictures of pages. Reading those isn't possible yet." | **Remove** |
| A link with no article on it (a login page, a paywall, a video) | "No article was found on that page. You can copy the text there and paste it instead." | **Paste text**, **Remove** |
| The page could not be reached | "That page couldn't be reached. Check the link and that this computer is online." | **Try again**, **Remove** |
| An empty file or empty paste | "There are no words in this to read." | **Remove** |

A failed item stays in the library with its message until it is removed: nothing disappears
without the person's doing.

## 3. Player

Goal: a person presses Play and listens, for an hour, without touching anything; and when
they do want to move, the text is the map.

**What is on the screen**

- **The text**, in a readable column. The sentence being spoken is marked, and inside it the
  word being spoken. The view follows the voice; scrolling by hand stops the following, and
  a **Back to where it's reading** button brings it back.
- **Pressing any sentence** starts reading from there.
- **Transport:** back one sentence, play or pause, forward one sentence.
- **Progress:** a bar for the whole document with chapter marks, time gone and time left
  ("12:40 · 31 min left"). A lighter fill shows how far ahead the audio is ready.
- **Speed:** 0.8×, 1×, 1.2×, 1.5×, 1.75×, 2×.
- **Voice:** the current voice's name; pressing it opens the voice picker of the first run.
  A change applies from the next sentence.
- **Sleep timer:** off, 15, 30, 45, 60 minutes, or "end of chapter". The last minute fades.
- **Text size** (four steps) and, for a document with chapters, **Chapters**.
- **Back to the library.** The place is remembered for every document.

**Keys**

| Key | Does |
| --- | --- |
| Space | Play or pause |
| Left, Right | Back or forward one sentence |
| Shift+Left, Shift+Right | Back or forward one paragraph |
| Up, Down | Faster, slower |
| Ctrl/Cmd +, − | Larger or smaller text |
| Escape | Back to the library |

**States**

| State | What the person sees |
| --- | --- |
| Ready | Play in focus, the first sentence marked. |
| Playing | The mark moves with the voice. Pause in place of Play. |
| Catching up | On a slow computer or at 2× the voice can run out of prepared audio. The play button shows a quiet progress ring and "Catching up…", then carries on by itself. Nothing needs pressing. |
| Preparing a long document | The lighter fill on the bar grows. Jumping far ahead of it shows "Catching up…" for a few seconds. |
| Finished | "The end." with **Listen again** and **Back to the library**; the next item in the library is offered if there is one. |
| Voices not downloaded yet (first run only) | "Almost ready: 80 of 99 MB" in place of Play. |
| Paused for more than half a minute | Nothing to see. Play then starts the sentence again from its beginning: the speakers were given back, so that a computer left alone can go to sleep. |

**On a phone** (the same screens, served to the phone's browser, milestone 4) the player is
one column: the text, and the transport in reach of a thumb at the foot. The phone's lock
screen shows the title with play, pause and skip.

## 4. A new version

Goal: somebody who does not know what an update is has the newest version, and never hears of
it while they are listening.

| Step | The person sees | The person does | Behind the screen |
| --- | --- | --- | --- |
| 1. Look | Nothing | | A few seconds after the app was opened, once a day at most, it asks whether there is a newer version, and fetches it. |
| 2. Ready | A line at the foot of the library: "Read Aloud 0.2.0 is ready." and one button, **Restart to update** | Goes on listening, for days if they like | It is on the computer, and stays there when the app is closed. |
| 3. Restart | "Restarting…", and the app closes and opens again with the same document at the same place, not playing | Presses **Restart to update** when it suits them | The new version takes the place of the old one. Library, voices and settings stay. |

- **No nagging.** One line, in one place. No window over the text, no sound, no mark on an icon,
  no second reminder. A screen reader finds the line where it is and is not told of it: it would
  talk over the voice.
- **Nothing is said of what goes wrong by itself.** Without internet, or when the look fails,
  there is no line. Settings has the last answer.
- **Where the app cannot replace itself** (it was installed as a package of the system) the
  line says "Read Aloud 0.2.0 is out." and the button **Get it** shows the page with the
  installers in the browser.

**In Settings, under About:** the version, **Check for updates**, and beside it the last answer.

| Situation | What it says |
| --- | --- |
| Nobody has looked yet | Nothing |
| It is looking | "Looking for a newer version…" |
| There is none | "You have the newest version." |
| It is being fetched | "Read Aloud 0.2.0 is on its way: 12 of 110 MB" |
| It is ready | "Read Aloud 0.2.0 is ready." and **Restart to update** in place of **Check for updates** |
| No internet | "The newest version couldn't be looked up. Check that this computer is online." |
| The connection broke off | "The newer version didn't arrive whole. Check for updates to try again." |
| The file is not the one that was signed | "What arrived was not the right file, so it was thrown away. Try again tomorrow. This version goes on working." |
| The disk is full | "There isn't enough free space for the newer version. Free some, and check again." |
| It could not take the old one's place | "Read Aloud 0.2.0 couldn't be put in the place of this version. Get it, and install it as you installed this one." and **Get it**. Also in the line at the foot of the library. |
| Anything else | "Could not check just now. Try again later." |

On a phone there is none of this: what it shows comes from the computer.

**Under it**, in three short paragraphs: what stays on the computer; the three times the app goes
online; that it is free software and has LAME in it. Then **Licences**, a page with one long text to
scroll, also by the arrow keys once it has the focus. Escape and **Back to Settings** lead back.

## 5. Save as MP3

Goal: a person has a book in the library and wants it on a phone's music app or an MP3 player,
for a walk. They say so once, go on with what they were doing, and are told when it is there.
It takes long: a book of four hours is about 35 minutes of work on a fast computer and two and
a half hours on a slow one. So nothing about it may hold them up, and nothing that was done is
done twice.

| Step | The person sees | The person does | Behind the screen |
| --- | --- | --- | --- |
| 1. Find it | **Save as MP3** behind the three dots of the book's row, between **Rename** and **Remove**. | Presses it | Nothing is written yet: the folder is only looked at. |
| 2. See what comes | A sheet, "Save “Middlemarch” as MP3". What is made ("A folder “Middlemarch” with 86 files, one for each chapter"), where it goes (the Music folder at first, and after that the folder that was chosen last), who reads it (the voice that is chosen in the player, at normal speed: a music player has a speed of its own), how long it is and how much room it takes, and about how long it takes: that is known once this computer has spoken anything since the app was opened, and until then it says so. | Presses **Save**, or first **Choose another folder**, which opens the system's own window | |
| 3. Go on | The sheet closes. At the foot of the library, where it is in sight whatever is on the page: "Middlemarch. Saving chapter 3 of 86, about 2 h left", a line that fills, and **Stop**. It says "Saving" because "Chapter 3 of 86" in the library is where the listener is. | Listens to something, adds something, or leaves | Listening comes first: whatever is to be heard now is made before the files are. The voice stays the one it began with. |
| 4. It is there | In the same place: "Saved. 86 files, 31 h 20 min", and "Copy the folder to your phone or music player to take it along." **Show in folder**, and a cross that clears the line. | Presses **Show in folder** | The system's file window opens with the folder marked in it, ready to be copied. |

- **One at a time.** A second book can be saved while the first is under way: it is listed under
  it, "Comes next". The computer would not be faster with both at once. What goes on always stands
  above what is stopped or done, since a low window shows only the first line or two.
- **Stop and Carry on.** Stop keeps every chapter that is whole ("Stopped. 12 of 86 chapters are
  saved.") and offers **Carry on**. Saving the same book into the same folder later does the same:
  the sheet says how many chapters are there already, and only the others are made.
- **Closing the app** asks nothing. What was under way or waiting carries on by itself at the next
  start; the sheet says so beforehand. What was stopped stays stopped.
- **The same book in another voice.** The sheet says "The 86 files that are there are read by Emma.
  They are replaced as soon as the first new one is ready", and the button says **Replace them**.
- **Everything is there already.** The sheet says so, and its button is **Show in folder**.
- **The voices are still on their way** (first run). It can be asked for all the same, and says
  "Waiting for the voices" until they are there.
- **Removing the book** from the library stops its saving. The question says so. The files stay.
- **On a phone** there is no such thing: the files are made and kept on the computer.

What can go wrong. In the sheet, before anything is done:

| Situation | Message | Button |
| --- | --- | --- |
| Something of that name is there, and Read Aloud did not make it (or made it from another text of the same title) | "There is something else called “Middlemarch” in that folder. It is left alone. Choose another folder, or give the book here another title first." | **Choose another folder** |
| The folder is gone: a stick that was pulled out | "That folder can’t be reached. If it is on a stick or another disk, plug that in." | **Choose another folder** |

And at the foot of the library, where it had got to:

| Situation | Message | Button |
| --- | --- | --- |
| The disk is full | "There is no room left on that disk. The chapters that are whole are still there. Make some room, or choose another folder." | **Try again**, **Choose another folder** |
| The folder cannot be written in | "Nothing can be saved in that folder. Choose another one." | **Try again**, **Choose another folder** |
| The stick was pulled out meanwhile, or the name was taken meanwhile | As above | **Try again**, **Choose another folder** |
| The voices need the graphics card, and it is gone, taken or does not work | "These voices need the graphics card. Something else is using the graphics card, a game perhaps. Close that, and try again.", or what else section 7 has for it | **Try again** |
| Anything else | "It couldn’t be saved." and the details on request | **Try again**, **Choose another folder** |

**Told to a screen reader:** that it has begun, "a quarter", "half" and "three quarters" of it with
the time left (at most once a minute, so nothing of a short text), and that it is saved, stopped,
or why it could not be. How far it is can be read at any time on the line itself. When the sheet
closes the focus is back on the three dots; when a line is cleared, on the next one, or else on
what stands under them.

## 6. How words are said

Goal: a name in the book is said wrong, again and again. The person says once how it is said, in a
way they would write it down for a friend, and never hears it wrong again.

| Step | The person sees | The person does | Behind the screen |
| --- | --- | --- | --- |
| 1. Find it | **How words are said** in Settings, under the voices and their sets: "When a name or a word is said wrong, write it here the way it sounds." and one button, **Add a word**. | Presses it | |
| 2. Write it | Two fields in the same place: **Word or name** and **Said like**. Under the second: "Write it the way it sounds, as you would for a friend: “win”. For a longer one, put hyphens between its parts and the loud part in capitals: “SUR-sha”." | Types "Nguyen", and "win" | |
| 3. Hear it | **Hear it** beside **Save**. It says what is in the second field, in the voice that is chosen. Pressed once more it stops. | Listens, changes a letter, listens again | What is being read pauses, as for a voice's sample. Nothing is kept yet. |
| 4. Keep it | The word is in the list with how it is said: **Nguyen** “win”, and behind it a button to hear it, **Change** and **Remove**. | Presses **Save**, and goes back to the book | It holds everywhere at once: here, on a phone, and in what is saved as MP3. If the sentence that was read has the word in it, it begins again. |

- **Plain letters only.** No phonetic signs, neither to type nor to see. "win", "coal", "SUR-sha": what
  is an English word is said as that word, and what is not is said by its letters.
- **The text stays as it is written.** The word on the screen is "Nguyen", and is marked while it is
  spoken.
- **Capitals count.** With a small letter a word is meant however it is written; with a capital only
  where it has one, so that "Reading" leaves "reading" alone. The form says so when the word begins
  with one. "Nguyen’s" is said with an s behind it, and "Nguyen-Smith" has the word in it.
- **A word that is there already** is said the new way from then on. There are never two.
- **Files that were saved** stay as they are. Saving the same thing again says how many of them have
  such a word in them, and makes only those again.
- **Before the voices are there** (first run) a word can be written down, and not heard: the button
  says why.
- **On a phone** the list is not shown. The words are the computer's: it does the speaking, for the
  phone too.

| Situation | Message under the field |
| --- | --- |
| No word | "Write the word or the name first." |
| Nothing in the second field, or something that is no plain letter | "Write how it sounds with the letters a to z, such as “win”." |

**Keyboard and screen readers.** **Add a word** and **Change** put the focus in the first field; Enter
saves; Escape leaves the form and nothing else. After **Save** the focus is on **Add a word** again, or
on the **Change** it came from; after **Remove** on the next word's, or on **Add a word**. Said
aloud: "Nguyen is said “win” from now on.", "Removed: Nguyen".

## 7. Sets of voices

Goal: somebody who does not like how the app reads finds another way of reading in a minute, by
hearing it. Nobody has to know what makes the difference: a set is some voices and the way they read.
It has a name, one line on what it is, one on what it asks of this computer, and one on what it costs.

| Set | Its line |
| --- | --- |
| **Standard** | "Comes with Read Aloud, and suits every computer." |
| **Storyteller** | "Twelve other voices. They read with more life in them, as somebody does who tells a story." |
| **Audiobook** | "Four voices that read as somebody does who reads books for a living." |
| **Characters** | "Nine voices, each with a character of its own: an old storyteller, a Scotsman, a man from London." |
| **Standard in full detail** | "The same voices in full detail. Standard is a smaller copy of them." |

It is in Settings, under **Sets of voices**, right below the voices. The way there from the player is
**More voices**, at the end of the list that its Voice button opens.

| Step | The person sees | The person does | Behind the screen |
| --- | --- | --- | --- |
| 1. Look | A row for each set. Under each, whether this computer keeps up with it. The one in use has the check mark; the others a button, **Get it (68 MB)**. A round button in front of each plays the voice that would read in that set, and **Hear its 12 voices** opens the names of all of them, each with a button of its own. | Plays some, reads what is said about this computer | The recordings come with the app, so every voice can be heard before anything is downloaded. If the app has not spoken since it was opened, it now says a few sentences to nobody, to find out how fast this computer is: some seconds, and nothing is heard. |
| 2. Get it | In the row: "On its way: 24 of 68 MB. It is used as soon as it is here.", a line that fills, and **Stop**. | Goes on listening, or leaves Settings | It is downloaded with the same care as the voices of the first run: it carries on where it stopped, and is checked. |
| 3. It is here | The check mark is at Storyteller, and the row says "Edwin reads. The other voices of this set are under Voice, above." If something is being read, it goes on at the same sentence, which is said once more by Edwin. | Listens, or chooses another of its voices | What was in use goes on speaking until the other one can. |
| 4. Change over | Every set that is here can be chosen, like the voices. | Presses a row | The same as step 3, in a second or two. "Getting it ready…" stands in the row meanwhile. |
| 5. Remove it | **Remove**, with a question: "Remove Storyteller from this computer?", "That gives back 68 MB. To use it again you would have to download it again.", and if it is the one in use, "Reading goes on in Standard." | **Remove**, or **Keep it** | The place in the text stays. |

**Which voice reads after a change.** Each set remembers the voice that was chosen last in it, and has it
again on the way back. Where none was ever chosen, it is the one most like the voice that read until then:
of the same accent and the same kind, so that somebody who listens to a British woman goes on listening to one.
Standard and Standard in full detail have the same voices, and so the same choice.

**The lists of voices**, in Settings and behind the player's Voice button, have the voices of the set that is
in use and no others: a voice of another set would come with a download and another way of reading.

**Whether this computer keeps up** is said in one sentence, in every row, before anything is
downloaded:

| | Measured | An estimate |
| --- | --- | --- |
| With time to spare | "This computer keeps up with it well, also at 2×." | "This computer should keep up with it well, also at 2×." |
| Just about | "This computer only just keeps up with it. There may be a wait now and then." | "This computer may only just keep up with it. There could be a wait now and then." |
| No | "This computer is too slow for it. The reading would stop again and again." | "This computer is probably too slow for it. The reading would stop again and again." |
| Not known yet | "Finding out how fast this computer is…" | |

Where any of them is an estimate, a line under the list says so: "What is said of a set that is not
in use is an estimate, from how fast this computer speaks now." A set that keeps up at
normal speed and not at 2× says that. Nothing is forbidden: whoever wants one that is too heavy for a slow
computer, to save books as MP3 over night say, can have it.

**Audiobook and Characters need a graphics card**, and are 1.7 and 2.7 GB. How fast the computer speaks
otherwise says nothing of them, so their row says what is to be expected of the card, until they have spoken here:
then it says what was measured, in the sentences above.

| | |
| --- | --- |
| It is being looked at: when the settings are opened, a moment on most computers | "Looking at this computer’s graphics card…" |
| A card with enough memory of its own | "Should run well on this computer’s graphics card." |
| One that shares the computer's memory, Apple's too, or one that nobody knows | "May be too slow on this computer’s graphics card. You can try." |
| No card | "Needs a graphics card with 4.5 GB of memory. This computer has none that it could use." |
| Too little memory on it | "Needs a graphics card with 4.5 GB of memory. This computer’s has 4 GB." |
| It cannot be asked | "Needs a graphics card, and this computer’s can’t be used just now. The other sets don’t need one." |
| A Mac with a system before 13.3 | "Needs a newer version of macOS: 13.3 or later." |

With the last four there is no button to get it. Every voice can be heard all the same, and what is here already can
be chosen and removed: the card may have come back.

**They take a few seconds to begin**, when they are chosen, when the app is started and when nothing was read for
ten minutes: until then the card's memory is somebody else's. Chosen, the row says "Getting it ready…". Whoever has
pressed Play and waits reads in the player "The voices are getting ready." The very first time on a computer it takes
longer, and both say so: "This first time it can take half a minute. After that it is a few seconds."

**When the card is gone or taken**, in the middle of a book or at the next start, the reading goes on by itself at the
same sentence, in Standard. A line in the player says why it sounds otherwise, with **Try Characters again** and a
cross. It is still the set that was chosen, and is tried again when the app is opened the next time.

| Situation | The line in the player |
| --- | --- |
| The card is not there: a laptop on its battery, a dock that was unplugged | "This computer’s graphics card can’t be found just now, and Characters needs it. Standard reads on." |
| Another program has its memory | "Something else is using the graphics card, a game perhaps, and Characters needs it. Standard reads on." |
| It stopped twice in a row | "Characters stopped working on this computer’s graphics card. Standard reads on." |
| Its file was damaged | "Characters was damaged, so it was thrown away. You can get it again in Settings. Standard reads on." |

**When it does not keep up after all.** The reading had to stop and wait twice within five minutes,
by itself. Then the player says in its bar "This computer doesn’t keep up with Standard in full detail." with
**Go back to Standard**, and a cross for somebody who would rather wait. Pressed, it says "Going back to
Standard…" until that is so. It is a line in the player, no window, and
it goes when the reading keeps up again. It is not said when no other set that is here would keep up, nor
when the computer has time to spare and something else held it up. A set with the same voices is offered before
one with others.

What can go wrong, in the row:

| Situation | Message | Button |
| --- | --- | --- |
| No internet, or it breaks off three times | "It couldn’t be downloaded. Check that this computer is online." | **Try again**, and **Remove** if a part of it is here |
| There is no room on the disk, which is looked at before anything is fetched | "There isn’t enough free space for it (68 MB needed)." | The same |
| The graphics card is not there now | "This computer’s graphics card can’t be found just now. If it is in a dock or a box of its own, connect that. Then try again." | **Try again**, **Remove** |
| Another program has its memory | "Something else is using the graphics card, a game perhaps. Close that, and try again." | The same |
| The card cannot be used for another reason | "It doesn’t work on this computer’s graphics card just now. Restart the computer, and try again." | The same |
| It arrived damaged twice, or was found to be damaged later, when it was opened (Standard speaks then) | "It was damaged, so it was thrown away. Try again, or tomorrow if that keeps happening." | **Try again** |
| It is here and cannot be opened: this computer has too little memory free, say | "It couldn’t be made ready. The reading goes on as before.", and the details on request | **Try again**, **Remove** |
| Stopped, or the app was closed meanwhile | "24 of 68 MB are here." | **Carry on**, **Remove** |
| Something is still to be saved as MP3 in it | "Something is still to be saved as MP3 with these voices. Let that finish, or take it off the list under the library. Then this can be removed." | |

**What else goes by it**

- **Saving as MP3** is done with the set that is in use when it is asked for, and stays with that one,
  like the voice. Where the files that are there are from another one, the sheet says so before they are
  replaced.
- **On a phone** there is no such choice: the voices are the computer's. When the set is changed at the
  computer while a phone plays, what is heard goes on to the end of its passage (some half a minute at
  most), and the next one is in the new set. The phone needs no tap for that. Its list of voices is the new
  one's, and it goes on in a voice by the same rule as the computer.
- **The samples of the voices** are those of the set in use.
- **How words are said** (section 6): a word has to be written down once, and is said so in every set.
- **The first run** is as it was: Standard, and no question.

**Told to a screen reader:** that another set is in use, or why it could not be had; that voices are getting
ready, for whoever waits; and that Standard reads on, and why. How far the download is
stands on the line itself.
