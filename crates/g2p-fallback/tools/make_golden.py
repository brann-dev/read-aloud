#!/usr/bin/env python3
"""Writes tests/golden_us.json and tests/golden_gb.json: what the Python model says for
every line of golden_words.txt. tests/golden.rs requires the Rust network to say the same.

How to run it, from any scratch folder (needs uv, and the network for the packages only):

    uv venv .venv
    uv pip install --python .venv/bin/python torch --index-url https://download.pytorch.org/whl/cpu
    uv pip install --python .venv/bin/python transformers
    .venv/bin/python -I PATH/TO/crates/g2p-fallback/tools/make_golden.py

The files in the crate were made with torch 2.16.0+cpu and transformers 5.27.1.

`FallbackNetwork` below is the class of that name in misaki/en.py (Apache-2.0,
https://github.com/hexgrad/misaki, commit fba1236595f2d2bf21d414ba6e57d25256afada3). Two
things are changed: the model comes from this crate's data/ folder instead of Hugging
Face, and it takes the word itself instead of a token object.
"""

import json
from pathlib import Path

import torch
from transformers import BartForConditionalGeneration

CRATE = Path(__file__).resolve().parent.parent


class FallbackNetwork:
    def __init__(self, british):
        self.device = torch.device("cpu")
        self.model = BartForConditionalGeneration.from_pretrained(
            CRATE / "data" / ("gb" if british else "us")
        )
        self.model.to(self.device)
        self.model.eval()
        self.grapheme_to_token = {g: i for i, g in enumerate(self.model.config.grapheme_chars)}
        self.token_to_phoneme = {i: p for i, p in enumerate(self.model.config.phoneme_chars)}

    def graphemes_to_tokens(self, graphemes):
        return [1] + [self.grapheme_to_token.get(g, 3) for g in graphemes] + [2]

    def tokens_to_phonemes(self, tokens):
        return "".join([self.token_to_phoneme.get(t, "") for t in tokens if t > 3])

    def __call__(self, word):
        input_ids = torch.tensor([self.graphemes_to_tokens(word)], device=self.device)
        with torch.no_grad():
            generated_ids = self.model.generate(input_ids=input_ids)
        return self.tokens_to_phonemes(generated_ids[0].tolist())


def main():
    text = (CRATE / "tools" / "golden_words.txt").read_text(encoding="utf-8")
    words = text.removesuffix("\n").split("\n")
    if len(set(words)) != len(words) or "" in words:
        raise SystemExit("golden_words.txt has an empty or a repeated line")

    for accent in ("us", "gb"):
        network = FallbackNetwork(british=accent == "gb")
        entries = [{"word": word, "phonemes": network(word)} for word in words]

        # The Rust crate refuses a word of 63 characters because the Python model cannot
        # read one either: it has 64 positions, and two are the start and end marks.
        try:
            network("a" * 63)
        except IndexError:
            pass
        else:
            raise SystemExit("the Python model took 63 characters: the crate's limit is wrong")

        path = CRATE / "tests" / f"golden_{accent}.json"
        path.write_text(
            json.dumps(entries, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
        )
        print(f"{path.name}: {len(entries)} words")


if __name__ == "__main__":
    main()
