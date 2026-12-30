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
5. **Graphics card or NPU.** Not used. Measure CoreML (Mac) and DirectML (Windows) against
   the processor before building it: correctness first, then speed. A level of voice quality from a
   heavier engine (item 61) would need it, and then more than a flag: each level would have to say what it
   can run on; "keeps up" would be measured for the card and not told from Standard's speed on the
   processor; the size of the card's memory would have to be known before a download; and a card that is
   busy or has gone would have to lead back to a level that runs without one.
7. **Unsigned installers.** Windows shows "Windows protected your PC" and Smart App
   Control refuses outright; macOS needs Open Anyway in System Settings
   ([install.md](install.md)). Free ways out: the Microsoft Store (MSIX) for Windows, and
   SignPath Foundation, which takes public projects such as this now is. For macOS there is
   none: Apple's
   programme is 99 dollars a year.
9. **Kokoro's training data** includes synthetic speech from commercial text-to-speech
   services, by its author's account. The weights are Apache-2.0; the owner should know.
10. **Other engines worth a listen.** Kokoro-Turbo is three times faster with the same
    voices (few downloads, lower scores in its own card); Phonon is small and fast but has
    no word times and voices described for customer service. Neither was listened to. The
    owner on Kokoro's voices, 2026-12-30: good enough for a release, and they could use work.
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
23. **A disk that is too full is noticed when it is.** The sheet says how much room is needed and not
    how much there is, which nothing in Rust's own library tells (`fs4` would).
31. **The app replacing itself was tried on Linux only**, with an AppImage and a made-up key. For
    Windows and macOS it was read in the plugin's source. With two versions, the older installed:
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
61. **What a level of voice quality from another engine still needs**, beside its entry in the list
    ([architecture.md](architecture.md#levels-of-voice-quality)). Its voices: a phone that has chosen one of
    Standard's own is refused when that level is in use, and a document that is saved in it keeps
    the voice's id only. Its memory: nothing asks how much this computer has, which was not needed for
    870 MB. Its speed at 2×: an engine that does not speak faster itself is measured at whatever speed
    is listened to, and that is taken for normal speed.
62. **Nobody has listened to Better beside Standard.** In numbers the pace and the pauses are the same, and the
    melody and the colour of the voice differ a little ([results](results/speech-engines.md)). Whether that is
    worth 326 MB is for an ear.
63. **A download that stands still.** If the connection dies without a word, as when a laptop sleeps, the
    download waits for as long as the system lets it, for the first voices too. Stop answers at once, but
    carrying on waits behind the dead connection until the app is opened anew. It needs a limit for
    silence on the line, which `ureq` has only for a download as a whole.
64. **Better on Windows and on a Mac** is tried by nobody yet. How it compares there with Standard is an
    estimate from other processors; Apple's were not measured at all.
81. **The voices of Ming and Qwen are built and not connected**
    ([architecture.md](architecture.md#the-voices-that-ask-for-a-graphics-card)). For a level of voice quality
    out of them: `build.yml` has to build the library and the helper and put both into the installers, with their
    notices; a level has to say that it asks for a card, and how much memory of it; its voices, samples and
    downloads (item 61); and the numbers have to be written out for it. The narration hands over sentences, and
    Qwen wants whole paragraphs: either it learns to, or Qwen reads worse.
82. **macOS 13.3.** The library asks for 13.3, the app for 13.0. Either the app asks for 13.3 as well, or the
    level is not offered below it.
83. **Neither Ming nor Qwen tells when a word is said.** With them only the piece that is heard can be marked,
    for Ming one to three sentences, for Qwen a paragraph. An estimate within it is not built.
84. **Ming and Qwen have spoken on one card only** (NVIDIA, Linux). On Windows and macOS only the processor has,
    on GitHub's machines. AMD's and Intel's cards, those built into a processor, every card on Windows, and
    Apple's are untried, and so is how long a first start takes there. Without the app:
    `cargo run --release -p readaloud-voices --example speak`.
85. **Ming leaves out a word now and then**, about one in a hundred. Asking for the piece again is built,
    noticing it is not: that needs a speech recogniser, or a look at the length of each piece.
86. **Neither has a speed.** Listening faster than normal needs the sound shortened without raising the voice.
87. **An open voice file keeps 2 to 4.5 GB of the card**, also while nothing is read. When to close it, for a
    game or after an hour's pause, is not decided. Opening it again takes 2 to 13 seconds.
