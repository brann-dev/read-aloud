# Open items

Not done, not decided, or not tried. Numbers stay: other pages name them.

1. **The name** stays "Read Aloud" unless a better one turns up (the owner, 2026-12-29).
   A new name before the first release to other people is cheap; after it, the identifier
   `io.github.brann-dev.read-aloud` names the folders the voices and settings are in.
3. **Unknown words.** A word that is in no dictionary is guessed from its spelling, and a
   guess ends after 18 sounds, so a very long unknown word loses its end. Words with
   letters that English does not have (東京) get no guess and are left out. The commonest names
   that were guessed wrong are in a list now
   ([results/pronunciation.md](results/pronunciation.md)); any other name may be wrong, and
   the person's own list is for those.
5. **Graphics card or NPU for the standard voices.** Not used: only Audiobook and Characters have a card do the work.
   Measure CoreML (Mac) and DirectML (Windows) against the processor before building it for Kokoro: correctness first,
   then speed.
7. **Unsigned installers.** Windows shows "Windows protected your PC" and Smart App
   Control refuses outright; macOS needs Open Anyway in System Settings
   ([install.md](install.md)). Free ways out: the Microsoft Store (MSIX) for Windows, and
   SignPath Foundation, which takes public projects such as this now is. For macOS there is
   none: Apple's
   programme is 99 dollars a year.
9. **Kokoro's training data** includes synthetic speech from commercial text-to-speech
   services, by its author's account. The weights are Apache-2.0; the owner should know.
11. **Other languages than English.** A document in another language is added like any other
    and read with English voices, which nobody can follow. `ingest` passes on the language a
    document says it is in, and the app does nothing with it; a text or a PDF seldom says.
14. **One phone has opened it**: the owner's got in from the picture and played (2026-12-30),
    on a Linux computer with `ufw` on and no rule added for it. Nothing below was gone through
    one by one. Before that it was tried only in Chromium on the same computer, muted; how
    phones play is from their makers' notes and sources. Somebody with an iPhone and somebody
    with an Android phone should still try:
    - Point the camera at the picture, open the link: is it in, without a warning in between?
      Android 17 may ask whether Chrome may reach the local network.
    - Play, and hear three paragraphs: is there a gap or a click where one file follows another?
    - Turn the screen off for ten minutes: does it go on? Then with another app in front.
    - On the lock screen: the title, pause, play again after five seconds and after a minute,
      back and forward by a paragraph. On iOS 27.3 the buttons may go ten seconds after a pause.
    - Press Skip near the end of a long paragraph with the screen off: is the lock screen still
      right after it?
    - Let a call come in, and pull the headphones out: is it paused, and does Play go on?
    - Choose another voice and another speed while it plays. On an iPhone this may ask for a tap
      ("Tap to carry on"): once is fine, each time is not.
    - Play a sample right after opening the page, as the very first thing that is tapped.
    - The sleep timer at "End of chapter". On an iPhone the last minute does not get quieter.
    - Close the app on the computer while the phone plays, open it again, press Try again.
    - Add a file from the phone, and a link.
    - Forget the phone at the computer while it adds a file of some 50 MB: does the page say that
      it has to be let in? Then add a film: is it refused as a kind of file that cannot be opened
      (up to 256 MB) or as too large?
    Also on Windows and on a Mac: the question about the firewall, and whether the picture has
    the right address.
15. **How long the first Play takes on a phone** with a slow computer. A piece is spoken whole
    before any of it is heard: 16 to 45 seconds of sound, so 3 to 15 seconds on a computer that
    speaks three to seven times faster than it plays, and up to 28 on the slowest that was
    measured. It begins when the document is opened, not at Play. The computer's own player cuts
    the first sentence to be heard sooner; for a phone that is more than a shorter cut. The
    pieces are the same for every voice and speed and known to the page beforehand, and the page
    goes from one to the next by their numbers. It would need files that begin at the sentence
    that was jumped to and end after six seconds or more (Android wants over five), an answer
    about their times that says how far each goes, a page that goes on from there, and files that
    grow with what the computer can do: the rest of a piece is not ready six seconds later.
16. **The computer goes to sleep while a phone listens.** At the computer the sound keeps it
    awake; a phone's does not. The page says that the computer has to stay on. Holding it awake
    needs a call of its own on each system.
17. **A new address for the computer.** When the router gives it another one, the page a phone
    has kept leads nowhere, and the phone has to be let in again: to its browser it is another
    site. A name in the house (`….local`) would stay, but not every Android phone finds one.
    With a VPN that takes all traffic the picture has the VPN's address, which no phone reaches.
18. **Speech that is kept outlives the document.** Removing a document leaves its sentences in the
    cache folder until others need the room.
19. **It is on in every network.** Once turned on, "Listen on my phone" also answers in a café's or
    a hotel's Wi-Fi when the computer is taken there: the screens to anybody, and everything else
    only to phones that were let in. Tying it to the network it was turned on in needs a way to
    know a network again, which is another one on each system.
20. **LAME is under the LGPL**, the one exception to the rule in [dependencies.md](dependencies.md).
    It is in the app now, for "Save as MP3".
    The owner has no strong view on the file type (2026-12-29), so MP3 stays. The app carries the
    notice and the texts, the repository is public, and each release has LAME's source beside the
    installers. One of LAME's files, `fft.c`, carries its author's own note
    from 1993 that it "may fall under" the GPL; LAME itself and the systems that ship it give
    it out under the LGPL.
21. **Saving as MP3 on Windows and on a Mac, and what comes after it.** The folder window and Show in
    folder were tried on Linux only. Somebody must try there: Save as MP3, Choose another folder
    (does the window open over the app, and begin in the Music folder?), Show in folder (is the
    folder marked?), a USB stick, and pulling it out in the middle. And with any system: copy the
    folder to a phone and to a music player. Do the chapters play in their order, with their names?
    Nobody has listened to a file yet.
22. **The computer goes to sleep while it saves**, and carries on when it is woken. A book that was to
    be saved overnight on a laptop is not. Holding it awake is the same call as in item 16.
23. **A disk that is too full for an MP3 is noticed when it is.** The sheet says how much room is needed and not
    how much there is. What is downloaded is held against that beforehand (`models::fetch_all`, with `fs4`), so it is
    there to be asked.
31. **The app replacing itself was tried on Linux only**, with an AppImage: from each release to the
    next, up to 0.3.0 ([results](results/installers.md)). For Windows and macOS it was read in the
    plugin's source. With two versions, the older installed:
    - Windows: does **Restart to update** show the progress bar and open the new version, without
      the blue box and without asking for an administrator? Is the reading at the place it was at?
      Is the entry in Settings, Apps the new version, and only one?
    - macOS, the app in Applications: does it open again without **Open Anyway**? Does macOS say that
      Read Aloud "was prevented from modifying apps"? An application without an Apple developer's
      signature has no maker that macOS could compare. Does the window come to the front? Tauri
      starts it in the background there.
    - macOS, the app started from its `.dmg` or from Downloads: does the line say that it could not
      be put in place, and does **Get it** open the page?
    - Both: is the question about incoming connections asked again, for listening on a phone?
    - Linux, `.deb` on Debian or Ubuntu: does the line say that a version is out, and does **Get it**
      open the browser?
33. **Updates are fetched whole**: 33 to 110 MB each time, also over a phone's connection. The system
    does not tell the app that a connection is paid for by the megabyte.
34. **Opening a file with the app from the file manager** is not built ([flows.md](ux/flows.md), section 2, names
    it). Three things to know first. Tauri's `fileAssociations` make the app the *default* for each kind on
    Windows (its installer writes the kind's own entry): to be offered only, it needs an installer hook that
    writes `OpenWithProgids`. On a Mac it is `rank: Alternate`, on Linux the `mimeType`s. And
    `tauri-plugin-single-instance`, which hands a second start's file to the first, finds the first by the
    app's identifier on the whole session: a hidden trial run would hand its files to the app somebody has
    open, so `hidden-app.sh` and `--check` have to be kept apart from it.
41. **Nobody has listened to a sentence that was made in pieces.** The numbers say that the joins
    are clean ([results/speech-engines.md](results/speech-engines.md)); whether the voice sounds
    as if it went on is for an ear. The three to begin with, the hardest first; the first two
    are held to be as slow as the slowest computer that was measured (Linux), and without
    `--pieces` each is made whole, to compare:

    ```
    slow() { READALOUD_THREADS=1 systemd-run --user --scope -q -p CPUQuota=64% "$@"; }
    slow target/release/readaloud speak --pieces --voice af_heart --out 1.wav "$(sed -n 9p scripts/long-sentences.txt)"
    slow target/release/readaloud speak --pieces --voice bm_george --out 2.wav "$(sed -n 3p scripts/long-sentences.txt)"
    target/release/readaloud speak --pieces --voice bf_emma --out 3.wav "$(sed -n 7p scripts/long-sentences.txt)"
    ```

    The first is cut where nobody pauses, before "and that nobody"; the second at a comma; the
    third as on a quick computer, at two commas.
42. **The computer and a phone at the same time.** They share the one engine, a sentence at a
    time. Play at the computer waits for the sentence that is being made for a phone: up to 3 s
    here, 14 s on the slowest computer that was measured.
51. **Nobody has listened to how words are said now.** It was measured by the sounds the voices are
    given. To hear: `readaloud speak` with sentences out of `crates/core/tests/said_two_ways.txt`,
    and the names in `corrections.txt`, above all the British ones, which were written down from
    dictionaries' notation and not from an ear.
52. **What is written short and is still said oddly:** 3/4 ("three four"), web addresses, 1914-18
    with a hyphen (one word), M. Morrel ("em"), and John Smith III ("three"). And "See Vol. 2" is
    cut in two sentences after "Vol.", with a pause there: the cut is `sentencex`'s. Also: a
    newspaper's "$3m" ("three em") and "£2bn" ("two"), "Ave." where it ends a sentence, a street's
    "Dr." ("doctor"), and a small Roman numeral ("scene ii").
53. **A new version of the rules has saved books offered again.** `READING` is in the engine's id,
    so after such an update "Save as MP3" says that the files are said in an older way, for every
    book, also where not one word in it is said otherwise; a book that was half saved is begun again.
    What is finished stays as it is until somebody presses Save. To be finer, the record of a chapter
    would need a fingerprint of its sounds, which takes some seconds for a book.
54. **An older app does not open the library** once this version has had it (the table of the
    person's own words is a new step of the file). That is how the library always did it; it is the
    first time since a release.
55. **The person's own words** go to no other computer and come from none: there is no file of them to
    save or to read in. And the phone neither shows nor changes them.
61. **The computer's own memory is not asked for.** Characters takes 2.1 GB of it beside the card's, and 0.8 GB for
    Audiobook; on a computer with little of it that may be felt, and nothing says so.
62. **Nobody has listened to Standard in full detail beside Standard.** In numbers the pace and the pauses are the same, and the
    melody and the colour of the voice differ a little ([results](results/speech-engines.md)). Whether that is
    worth 326 MB is for an ear.
63. **A download that stands still.** If the connection dies without a word, as when a laptop sleeps, the
    download waits for as long as the system lets it, for the first voices too. Stop answers at once, but
    carrying on waits behind the dead connection until the app is opened anew. It needs a limit for
    silence on the line, which `ureq` has only for a download as a whole.
64. **Standard in full detail on Windows and on a Mac** is tried by nobody yet. How it compares there with Standard is an
    estimate from other processors; Apple's were not measured at all.
71. **Storyteller on Windows and on a Mac** is tried by nobody yet. It is compiled there, and its makers give out
    the same code for both. Somebody should fetch it there and hear a page at 1× and at 2×: does it sound as on
    Linux, does the marked word keep up, and is what Settings says about the speed true?
72. **Storyteller on a processor without AVX2** (before 2013, and some cheap ones since) works in plain code. How
    slow that is was not measured. The app finds out once the set speaks; until then it promises too much.
73. **Nobody has listened to Storyteller as the app has it**: the twelve voices, a page at 1.5× and 2×, where the
    sound is pushed together and not spoken faster, the words that it is given in other letters, and the marked
    word while it reads.
74. **Names in Storyteller.** By a recogniser's ear 29 in a hundred of the names in `corrections.txt` are still
    said wrong ([results](results/pronunciation.md#storyteller)); names that are in no list were not measured.
    A person can write one down; that works for two of three, and which part is the loud one gets lost. "Hear it"
    says the word alone, where Phonon is less sure than in a sentence: it can sound right there and wrong in the
    text, or the other way round.
75. **Storyteller now and then leaves a word out or says one twice.** In the twelve voices it was 0 to 4 words of
    458; in some of those that are not offered a whole sentence, or a "Sir" that was said twice. Its makers know
    of such cases. The app only notices a sentence that has no end.
76. **Phonon has more voices**: some are characters, an old wizard and a fairy godmother among them. They are
    understood as well as the others. The words' times are a little less exact in them. Whether they are wanted in
    an app that reads books is for the owner.
81. **Audiobook and Characters in an installed app** were tried by nobody. In question are whether the program is found
    beside the app and its library in the resources, whether a virus scanner or macOS holds it up, and whether it goes
    when the app is closed. `read-aloud --check FILE` says in its line "graphics card:" what the program answered.
82. **macOS 13.0 to 13.2.** The library asks for 13.3 and the app for 13.0. Below it the two sets are not offered, by the
    number that the system gives itself (`voices::cards`). Nobody has such a Mac to see it.
84. **Ming and Qwen have spoken on one card only** (NVIDIA, Linux; also from the released AppImage). On Windows and
    macOS only the processor has, on GitHub's machines. AMD's and Intel's cards, those built into a processor, every card on Windows, and
    Apple's are untried, and so is how long a first start takes there. What Settings says of such a card before the
    voices have spoken is a guess: "Should run well" goes by its memory alone. Without the app:
    `cargo run --release -p readaloud-voices --example speak`. On GitHub's Mac a stand-in for that program, which rests
    for a fifth of the time of its sound, took nearly all of it (2026-12-30). If that is how sound comes from one
    program to the other on macOS and not that machine's clock, a Mac's Settings will say that it does not keep up.
85. **Audiobook leaves out words**: Ming skips a phrase in about one sentence of ten. It is noticed by the words' times and
    said again, and one in seventeen of a hard text still lacks something
    ([results/helper.md](results/helper.md#words-that-are-left-out)). What stays: a sentence whose beginning is heard
    already, as the first after Play, is not said again; a single short word is not noticed; and one that lacks words
    three times is read as it is.
87. **A game that is started while a book is read.** The card's memory is given back when another set is chosen or
    nothing was read for ten minutes, and where a game has it already, Standard reads. But nothing notices that a game
    would like to have it in the middle of a book: on Windows the driver may move the voices out, and the reading gets
    slow; the player offers Standard then.
91. **Headings that the app is not told of** are read as paragraphs: 0.9 s before and after them, and not 1.6
    and 1.1. A pasted text has none, not even its first line, which the screen shows as the title: only the
    clipboard's plain text is taken. In a text file only the lines that name a chapter count. In a web page a
    paragraph in bold is one, and so is, in an e-book, a heading inside a chapter that is a paragraph with a
    look of its own.
92. **After a very short chapter it is quiet for longer on a phone.** A piece is made up to 5.5 s with silence,
    because Android takes a shorter one for a passing sound. After a chapter that is nothing but its name
    ("Part Two") that is more than four seconds, where the computer and a saved file have 1.6. And between any two
    pieces there is the moment that the browser takes: 6 ms in Chromium on a computer, not measured on a phone.
93. **Files that were saved with the gaps of before stay as they are**, and a book that was half saved then has
    both in it. The record beside the files does not say with which gaps they were made. If it did, every book
    that was ever saved would be offered again, as in item 53.
94. **Where every line is a paragraph** each is 0.9 s from the next: the entries of a list, the rows of a table,
    a dialogue. The page on which the gaps were chosen has none of these, and nobody has listened to one. Two
    headings in a row ("Part One", "The Lamp") are 1.6 s apart.
101. **Characters for cards with less memory.** Qwen3-TTS 0.6B needs 3.6 GB of the card where the 1.7B file needs 4.5.
    It is known to `voices::files` and measured, and not offered: the owner heard and accepted the larger one.
102. **Nobody has listened to Audiobook and Characters as the app reads them**: each sentence cut out of the sound of
    several and set apart by the app's own gaps, the marked word, 1.5× and 2×, where the sound is pushed together,
    and, in Audiobook, the sound of the room that changes from piece to piece.
103. **Their voice files are in the repository of audio.cpp's makers** on Hugging Face, pinned by version and by
    SHA-256. If it is taken down, the two sets cannot be fetched any more. Audiobook's (1.7 GB) could lie with a
    release of the app; the one for Characters is over the 2 GiB that GitHub takes, and would have to be cut in two.
104. **Two who listen with the same set** (the computer and a phone) get shorter pieces: a sentence that is asked for in
    another place ends the paragraph that is being made, and its next sentence begins a new one. In Audiobook that is
    one more change of the room, in Characters one of the tone.
105. **After the computer has slept** the program that speaks may have lost the card. It is started again and the sentence
    is asked for once more, which was tried by ending it by hand and not with a sleeping computer.
