# Open items

Not done, not decided, or not tried. Numbers stay: other pages name them.

1. **The name, and the identifier.** "Read Aloud" and `io.github.brann-dev.read-aloud` are
   working choices. The identifier names the folders the app keeps its voices and settings
   in, and later the updater: settle both before the first release that other people install.
2. **Which wireframe direction.** The app is built in reading-room
   ([ux/wireframes/README.md](ux/wireframes/README.md)). The owner has not chosen.
3. **Unknown words.** A word that is in no dictionary is guessed from its spelling, and a
   guess ends after 18 sounds, so a very long unknown word loses its end. Words with
   letters outside a to z (café, 東京) get no guess and are left out. Nobody has listened
   to how good the guesses are.
4. **The dictionaries' origin.** `misaki-rs` carries misaki's "gold" and "silver"
   pronunciation dictionaries under MIT. The silver one was made by running espeak-ng
   (GPL-3.0) over a word list. Whether a list of pronunciations made that way carries
   anything of the GPL is the owner's call; the gold one alone would mean more guessed words.
5. **Graphics card or NPU.** Not used. Measure CoreML (Mac) and DirectML (Windows) against
   the processor before building it: correctness first, then speed.
6. **On Windows, the voices need Microsoft's Visual C++ runtime.** `onnxruntime.dll` asks
   for `MSVCP140.dll`, `MSVCP140_1.dll`, `VCRUNTIME140.dll` and `VCRUNTIME140_1.dll` (the
   Build workflow prints it; the app itself asks for none). A Windows that never had the
   runtime installed lacks them, and the app then says only "Something went wrong."
   [install.md](install.md) tells a tester what to install. The choices: carry Microsoft's
   four files beside the app (about 1 MB, free to pass on under Visual Studio's terms, not
   open source, no administrator needed); build ONNX Runtime ourselves with the runtime
   inside (open source only; about an hour of Windows CI for each ONNX Runtime version,
   and a place to keep the result); or have the installer run Microsoft's own installer
   (asks for an administrator).
7. **Unsigned installers.** Windows shows "Windows protected your PC" and Smart App
   Control refuses outright; macOS needs Open Anyway in System Settings
   ([install.md](install.md)). Free ways out: the Microsoft Store (MSIX) for Windows, and
   SignPath Foundation once the project is public. For macOS there is none: Apple's
   programme is 99 dollars a year.
8. **The repository is private.** Auto-update and free CI minutes need it public. A full
   three-system build costs about 90 of a private repository's 2,000 monthly minutes
   (macOS counts tenfold, Windows double); the Build workflow can build one system only.
9. **Kokoro's training data** includes synthetic speech from commercial text-to-speech
   services, by its author's account. The weights are Apache-2.0; the owner should know.
10. **Other engines worth a listen.** Kokoro-Turbo is three times faster with the same
    voices (few downloads, lower scores in its own card); Phonon is small and fast but has
    no word times and voices described for customer service. Neither was listened to.
