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
