# Installers: what was measured

Built by the Build workflow on GitHub's machines, 2026-12-30, version 0.2.0 at commit
`88ae4f2`. Each was then installed there as a person would and the app it left tried itself
(`read-aloud --check`, [src-tauri/src/check.rs](../../src-tauri/src/check.rs)).

| System | Installer | Size | The installed app's own check |
| --- | --- | --- | --- |
| Windows x64 | NSIS `-setup.exe`, run silently | 31.4 MiB | page after 0.2 s; voices downloaded and open after 6.6 s; no sound device there, and the app said so |
| macOS, Apple silicon | `.dmg`, the app copied out of it | 43.8 MiB | page after 2.0 s; voices after 9.1 s; a sentence played to its end in 3.1 s |
| Linux x64 | `.deb`, installed with apt | 45.4 MiB | page after 0.7 s; voices after 6.3 s; no sound device there, and the app said so |
| Linux x64 | `.AppImage` | 116.7 MiB | the same, with the voices already there |

- **The AppImage built on Ubuntu 22.04 ran on Arch Linux.** The owner ran the first one
  (milestone 1) there by hand and listened. This one was started out of sight
  (`scripts/dev/hidden-app.sh`) on an empty folder: it fetched the voices, read the story that
  comes with it with the word marked, and showed the three sets of voices in Settings. Nobody has
  listened to it.
- **macOS**: the app and the ONNX Runtime library in it are signed ad hoc, and `codesign
  --verify --deep --strict` accepts the bundle.
- **Nobody has installed one by hand yet** on Windows or macOS, and nobody has heard one
  there: the build machines have no speakers (Windows, Linux) or nobody at them (macOS).
- **Windows**: `onnxruntime.dll` asks for four files of Microsoft's Visual C++ runtime. The
  installer puts them beside the program, and the installed app took all four from there.
  The build machine has the runtime installed as well, so this shows where the app looks
  first, not that it starts on a Windows without it: that is untried.

## The app replacing itself

Tried on Arch Linux on 2026-12-29 with AppImages built here (139 MiB), a key made for the trial, and a
server on the same computer.

| Offered to version 0.1.0 | What it did |
| --- | --- |
| 0.2.0, signed with our key | Asked 5 s after the start and fetched it while a text was read aloud, which went on. After **Restart to update** the file was the new one byte for byte, and 0.2.0 opened at the sentence that was being read and could play. |
| 0.2.0, signed with another key | Fetched, refused, thrown away. The app and its file stayed as they were. |
| 0.0.9 with its right signature, announced as 0.2.0 | Fetched, refused, thrown away. |
| 0.0.9, announced as 0.0.9 | Not fetched: "You have the newest version." |
| 0.2.0, to the program out of the `.deb` (unpacked, not installed) | Asked, fetched nothing, said that it is out; **Get it** called the system's browser with the page's address. |
| Nothing yet, at the real address on GitHub | Nothing on the screen; Settings say that it could not check just now. |
| No server | Nothing on the screen; only Settings say that nobody was reached. |

What the server was sent is in [privacy.md](../privacy.md), header by header.

The Build workflow signed the file for each system with the real key (run 52659948943,
2026-12-29): the AppImage, the Windows installer and the Mac's `.app.tar.gz` (40.5 MiB).
`scripts/latest-json.mjs`, run by hand on what it built, held all three against the key in
`tauri.conf.json` and wrote a `latest.json` for 0.1.0.

**Release 0.2.0** (2026-12-30): the tag's build ended in a draft with the five files, `latest.json`
and LAME's source; the three files it names fit their signatures and the key.

**From the released 0.1.0 to the released 0.2.0** (Arch Linux, the AppImage, out of sight): 0.1.0 had
a voice chosen and a story left off in its middle. It had looked for a newer version that day already
and did not look again by itself; after **Check for updates** in Settings it said within 25 s that
0.2.0 was ready. After **Restart to update** its file was the release's, byte for byte, and 0.2.0
opened the library at the same sentence, in the same voice, and read on. On Windows and on a Mac
nobody has seen it ([open-items.md](../open-items.md), item 31).
