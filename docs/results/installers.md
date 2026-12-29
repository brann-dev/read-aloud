# Installers: what was measured

Built by the Build workflow on GitHub's machines, 2026-12-29, version 0.1.0. Each was then
installed there as a person would and the app it left tried itself
(`read-aloud --check`, [src-tauri/src/check.rs](../../src-tauri/src/check.rs)).

| System | Installer | Size | The installed app's own check |
| --- | --- | --- | --- |
| Windows x64 | NSIS `-setup.exe`, run silently | 21.7 MiB | page after 0.2 s; voices downloaded and open after 6.3 s; no sound device there, and the app said so |
| macOS, Apple silicon | `.dmg`, the app copied out of it | 32.2 MiB | page after 1.4 s; voices after 9.3 s; a sentence played to its end |
| Linux x64 | `.deb`, installed with apt | 32.8 MiB | page after 0.8 s; voices after 4.5 s; no sound device there, and the app said so |
| Linux x64 | `.AppImage` | 105.1 MiB | the same, with the voices already there |

- **The AppImage built on Ubuntu 22.04 ran on Arch Linux**: first run, download, a text
  read to its end with the words marked.
- **macOS**: the app and the ONNX Runtime library in it are signed ad hoc, and `codesign
  --verify --deep --strict` accepts the bundle.
- **Nobody has installed one by hand yet** on Windows or macOS, and nobody has heard one
  there: the build machines have no speakers (Windows, Linux) or nobody at them (macOS).
- **Windows**: `onnxruntime.dll` asks for Microsoft's Visual C++ runtime, which the build
  machine has ([open-items.md](../open-items.md), item 6).
