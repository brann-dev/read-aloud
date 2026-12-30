# Installers: what was measured

Built by the Build workflow on GitHub's machines, 2026-12-29, version 0.1.0 at commit
`77a6550` (the desk layout, the library, files and web pages, listening on a phone). Each
was then installed there as a person would and the app it left tried itself
(`read-aloud --check`, [src-tauri/src/check.rs](../../src-tauri/src/check.rs)).

| System | Installer | Size | The installed app's own check |
| --- | --- | --- | --- |
| Windows x64 | NSIS `-setup.exe`, run silently | 26.7 MiB | page after 0.2 s; voices downloaded and open after 4.4 s; no sound device there, and the app said so |
| macOS, Apple silicon | `.dmg`, the app copied out of it | 37.9 MiB | page after 1.4 s; voices after 14.3 s; a sentence played to its end in 2.6 s |
| Linux x64 | `.deb`, installed with apt | 39.1 MiB | page after 0.8 s; voices after 4.4 s; no sound device there, and the app said so |
| Linux x64 | `.AppImage` | 110.9 MiB | the same, with the voices already there |

- **The AppImage built on Ubuntu 22.04 ran on Arch Linux.** The owner ran the first one
  (milestone 1) there by hand and listened. This one was started out of sight
  (`scripts/dev/hidden-app.sh`) on a folder as the first one leaves it, the voices there
  and a voice chosen: no welcome again, the chosen voice kept, the story read with the
  words marked. Nobody has listened to it.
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
2026-12-29): the AppImage, the Windows installer and the Mac's `.app.tar.gz` (40.1 MiB).
`scripts/latest-json.mjs`, run by hand on what it built, held all three against the key in
`tauri.conf.json` and wrote a `latest.json` for 0.1.0. No release was made.
