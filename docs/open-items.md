# Open items

Not done, not decided, or not tried. Numbers stay: other pages name them.

1. **The name** stays "Read Aloud" unless a better one turns up (the owner, 2026-12-29).
   A new name before the first release to other people is cheap; after it, the identifier
   `io.github.brann-dev.read-aloud` names the folders the voices and settings are in.
3. **Unknown words.** A word that is in no dictionary is guessed from its spelling, and a
   guess ends after 18 sounds, so a very long unknown word loses its end. Words with
   letters outside a to z (café, 東京) get no guess and are left out. Nobody has listened
   to how good the guesses are. Two of the voices' own names, Nicole and Fenrir, are guessed
   wrong; in their samples the right sounds are given by hand.
5. **Graphics card or NPU.** Not used. Measure CoreML (Mac) and DirectML (Windows) against
   the processor before building it: correctness first, then speed.
7. **Unsigned installers.** Windows shows "Windows protected your PC" and Smart App
   Control refuses outright; macOS needs Open Anyway in System Settings
   ([install.md](install.md)). Free ways out: the Microsoft Store (MSIX) for Windows, and
   SignPath Foundation once the project is public. For macOS there is none: Apple's
   programme is 99 dollars a year.
8. **The repository is private** until the app is done (the owner, 2026-12-29). Auto-update
   needs it public, or a place of its own for the update files.
9. **Kokoro's training data** includes synthetic speech from commercial text-to-speech
   services, by its author's account. The weights are Apache-2.0; the owner should know.
10. **Other engines worth a listen.** Kokoro-Turbo is three times faster with the same
    voices (few downloads, lower scores in its own card); Phonon is small and fast but has
    no word times and voices described for customer service. Neither was listened to.
11. **Other languages than English.** A document in another language is added like any other
    and read with English voices, which nobody can follow. `ingest` passes on the language a
    document says it is in, and the app does nothing with it; a text or a PDF seldom says.
14. **No phone has opened it.** Listening on a phone was tried only in Chromium on the same
    computer, muted. How phones play is from their makers' notes and sources. Somebody with an
    iPhone and somebody with an Android phone must try:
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
    The owner has no strong view on the file type (2026-12-29), so MP3 stays. Before an installer
    with it goes to other people, the repository must be public (item 8) and the app carry the
    notice and the licence texts. One of LAME's files, `fft.c`, carries its author's own note
    from 1993 that it "may fall under" the GPL; LAME itself and the systems that ship it give
    it out under the LGPL.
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
