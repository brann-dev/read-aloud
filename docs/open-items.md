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
12. **Links from a phone** (milestone 4) must be fetched with `Reach::Public`. The library does
    not keep how a link came: trying one again at the computer would fetch it with
    `Reach::Anywhere`, into the home network. Keep it with the entry before a phone can add one.
13. **Files wait in memory.** Everything that is dropped at once is held whole, up to 256 MB a
    file, until its turn comes. Twenty scanned books would take gigabytes for some seconds.
14. **LAME is under the LGPL**, the one exception to the rule in [dependencies.md](dependencies.md),
    decided by the builder and for the owner to confirm. Before an installer with it goes to other
    people, the repository must be public (item 8) and the app carry the notice and licence texts.
