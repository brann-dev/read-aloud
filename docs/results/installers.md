# Installers: what was measured

Built by the Build workflow on GitHub's machines, 2026-12-29, version 0.1.0. Each was then
installed there as a person would and the app it left tried itself
(`read-aloud --check`, [src-tauri/src/check.rs](../../src-tauri/src/check.rs)).

| System | Installer | Size | The installed app's own check |
| --- | --- | --- | --- |
| Windows x64 | NSIS `-setup.exe`, run silently | 21.9 MiB | page after 0.2 s; voices downloaded and open after 5.9 s; no sound device there, and the app said so |
| macOS, Apple silicon | `.dmg`, the app copied out of it | 32.2 MiB | page after 1.6 s; voices after 12.8 s; a sentence played to its end |
| Linux x64 | `.deb`, installed with apt | 32.8 MiB | page after 1.3 s; voices after 6.7 s; no sound device there, and the app said so |
| Linux x64 | `.AppImage` | 105.1 MiB | the same, with the voices already there |

- **The AppImage built on Ubuntu 22.04 ran on Arch Linux**: first run, download, a text
  read to its end with the words marked. The owner ran it there by hand and listened.
- **macOS**: the app and the ONNX Runtime library in it are signed ad hoc, and `codesign
  --verify --deep --strict` accepts the bundle.
- **Nobody has installed one by hand yet** on Windows or macOS, and nobody has heard one
  there: the build machines have no speakers (Windows, Linux) or nobody at them (macOS).
- **Windows**: `onnxruntime.dll` asks for four files of Microsoft's Visual C++ runtime. The
  installer puts them beside the program, and the installed app took all four from there.
  The build machine has the runtime installed as well, so this shows where the app looks
  first, not that it starts on a Windows without it: that is untried.
