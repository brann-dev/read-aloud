# Where these files come from

Two small networks by Peter Reid that turn an English word into phonemes. The files are
unchanged. The model cards name the licence, Apache-2.0, in their header; neither
repository has a licence file or a copyright line.

## `us/`

- Repository: <https://huggingface.co/PeterReid/graphemes_to_phonemes_en_us>
- Commit: `a5631b285d18d59483c32c0c3379cb9fac924f4b`
- Licence: Apache-2.0

| File | SHA-256 |
| --- | --- |
| `model.safetensors` | `dc4a02e62d4fcb4bb4097ecf00db89b8e1a12a549a52ab6adfbba220b80a55c5` |
| `config.json` | `8deb3537fb29c63cd9f20d75515ae06e4c92f1b6db0703a2d45bca95b33a53a4` |
| `generation_config.json` | `79a11240b01c6d34cab0b122b63a2b2dd5938c4d37d1530e14144d27e8ba6272` |

## `gb/`

- Repository: <https://huggingface.co/PeterReid/graphemes_to_phonemes_en_gb>
- Commit: `d8357d5067fa26a5c34134d6bbcf4bbf000c0ac8`
- Licence: Apache-2.0

| File | SHA-256 |
| --- | --- |
| `model.safetensors` | `4994f474bb6f4584076a4e98189caaec11aa3f773a0d82d5bc263a03dd07e703` |
| `config.json` | `e4f248e6af0cfb6cb54aea6ff0168d16b6f3cdabed438c487cde4ab0815d1bac` |
| `generation_config.json` | `79a11240b01c6d34cab0b122b63a2b2dd5938c4d37d1530e14144d27e8ba6272` |

`generation_config.json` is only for `tools/make_golden.py`; the crate does not read it.

A file's address is `https://huggingface.co/OWNER/REPO/resolve/COMMIT/FILE`.
