# Read Aloud

Turns text into narrated audio on your own computer, with the words lit as they are
spoken. No account, no cloud, nothing leaves the device. Windows, macOS and Linux.

It is being built: [docs/ux/flows.md](docs/ux/flows.md) says what it will do, and
[docs/ux/wireframes/](docs/ux/wireframes/) how it will look.

## Working on it

Rust (the version in `rust-toolchain.toml`, which `rustup` installs by itself) and Node 22
or newer.

| | |
| --- | --- |
| `node scripts/fetch-onnxruntime.mjs` | Fetches ONNX Runtime for this computer, once (checked against a pinned SHA-256). |
| `cargo run --release -p readaloud-cli -- fetch` | Downloads the voices into `vendor/models` (99 MB). |
| `cargo run --release -p readaloud-cli -- speak --out out.wav "Some text."` | Speaks to a WAV file. `--voice ID`, `--words` for the time of every word, `--file` for a text file. |
| `cargo test --workspace` | The tests. They need neither the voices nor ONNX Runtime. |
| `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all --check` | What CI also runs. |

## What is where

| | |
| --- | --- |
| `crates/core` | Everything that is not a window: text into sentences, the speech engine, word timings, the download of the voices, preparing sentences ahead. |
| `crates/g2p-fallback` | Pronunciations for words no dictionary has: a small network in plain Rust. |
| `crates/cli` | `readaloud`, the core on the command line. |
| `scripts/` | What a build needs fetched. |
| `docs/` | The flows, the wireframes. |

Licence: Apache-2.0. What it is built from, and under which licences:
[docs/dependencies.md](docs/dependencies.md).
