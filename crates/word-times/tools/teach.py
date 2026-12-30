"""Teaches the network of `readaloud-word-times` and writes data/weights.bin.

    python tools/teach.py FOLDER... --out data/weights.bin [--rounds 40] [--check FOLDER]

Each FOLDER was made by the example `timed_sounds` of readaloud-core: sentences that Kokoro spoke, with the
time of every sound as Kokoro gives it. data/NOTICE.md says what the weights in the repository were
taught with. Needs numpy and torch (2.x), and some minutes on a processor.

What is worked out here has to be what src/spectrum.rs, src/network.rs and src/path.rs work out;
tests/golden.json, which this writes too, is what they are held against.
"""
import argparse
import json
import pathlib
import random

import numpy as np
import torch
from torch import nn

RATE = 24_000
BANDS = 40
# After "nothing is said". The same row as SOUNDS in src/network.rs.
SOUNDS = "AIOWYQaiuɑɔəɛɜɪʊʌæᵊᵻɐɒbdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθTʔ"
ROW = {sound: row + 1 for row, sound in enumerate(SOUNDS)}
PAUSE, UNKNOWN = 0, -100
WIDTH, REACH, APART = 96, 7, (1, 1, 2, 2, 3)


# ------------------------------------------------------------------ the sound, as src/spectrum.rs has it


def shares(n_fft):
    heard = lambda hz: 2595 * np.log10(1 + hz / 700)
    edges = 700 * (10 ** (np.linspace(heard(60), heard(7600), BANDS + 2) / 2595) - 1)
    hz = np.arange(n_fft // 2 + 1) * RATE / n_fft
    up = (hz[None] - edges[:-2, None]) / (edges[1:-1] - edges[:-2])[:, None]
    down = (edges[2:, None] - hz[None]) / (edges[2:] - edges[1:-1])[:, None]
    return np.maximum(0, np.minimum(up, down)).astype(np.float32)


WINDOW, STEP, N_FFT = RATE * 25 // 1000, RATE // 100, 1024
SHARES, SHAPE = shares(N_FFT), np.hanning(WINDOW + 1)[:-1].astype(np.float32)


def loudness(sound):
    padded = np.concatenate([np.zeros(WINDOW // 2, np.float32), sound, np.zeros(WINDOW, np.float32)])
    rows = np.lib.stride_tricks.sliding_window_view(padded, WINDOW)[::STEP][: len(sound) // STEP + 1] * SHAPE
    power = np.abs(np.fft.rfft(rows, N_FFT)) ** 2 / SHAPE.sum() ** 2
    return np.log(power @ SHARES.T + 1e-9).astype(np.float32)


def without_colour(bands):
    loudest = bands.max(1)
    mean = bands[loudest > loudest.max() - 8].mean(0)
    return np.clip((bands - mean) / 3, -4, 4).astype(np.float32)


# ------------------------------------------------------------------ what Kokoro said, and when


def read(folder):
    folder = pathlib.Path(folder)
    for line in (folder / "sounds.jsonl").read_text().splitlines():
        said = json.loads(line)
        said["sound"] = np.fromfile(folder / f"{said['row']}.f32", "<f4")
        yield said


def answers(said, bands):
    """Which sound each step is. A mark or a space is a pause where it is quiet, and otherwise nothing that can
    be taught: Kokoro gives every space a fortieth of a second, also where no voice pauses."""
    items = []
    for sound, start, end in said["sounds"]:
        if sound == "ː" and items:
            items[-1][2] = end
        elif sound in "ˈˌ":
            items.append(["stress", start, end])
        else:
            if items and items[-1][0] == "stress":
                start = items.pop()[1]
            items.append([sound, start, end])
    loudest = bands.max(1)
    quiet = loudest < loudest.max() - 7.5
    out = np.full(len(bands), UNKNOWN)
    if not items:
        return out
    items = [[" ", 0, items[0][1]], *items, [" ", items[-1][2], len(bands) * 10]]
    for sound, start, end in items:
        steps = slice(-(-start // 10), -(-end // 10))
        out[steps] = ROW[sound] if sound in ROW else np.where(quiet[steps], PAUSE, UNKNOWN)
    return out


# ------------------------------------------------------------------ the network, as src/network.rs has it


class Network(nn.Module):
    def __init__(self):
        super().__init__()
        self.first, self.first_norm = nn.Conv1d(BANDS, WIDTH, 5, padding=2), nn.BatchNorm1d(WIDTH)
        along = lambda apart: nn.Conv1d(WIDTH, WIDTH, REACH, padding=apart * (REACH // 2), dilation=apart, groups=WIDTH)
        self.along = nn.ModuleList(along(apart) for apart in APART)
        self.mix = nn.ModuleList(nn.Conv1d(WIDTH, WIDTH, 1) for _ in APART)
        self.norms = nn.ModuleList(nn.BatchNorm1d(WIDTH) for _ in APART)
        self.last = nn.Conv1d(WIDTH, len(SOUNDS) + 1, 1)

    def forward(self, values):
        values = torch.relu(self.first_norm(self.first(values)))
        for along, mix, norm in zip(self.along, self.mix, self.norms):
            values = values + torch.relu(norm(mix(along(values))))
        return self.last(values)

    def numbers(self):
        """In the order in which src/network.rs reads them, with the norms worked into the layers before them."""

        def with_norm(layer, norm):
            scale = norm.weight / torch.sqrt(norm.running_var + norm.eps)
            return layer.weight * scale[:, None, None], norm.bias + (layer.bias - norm.running_mean) * scale

        weights, bias = with_norm(self.first, self.first_norm)
        yield from (weights.transpose(1, 2), bias)  # step by step, and in each band by band
        for along, mix, norm in zip(self.along, self.mix, self.norms):
            yield from (along.weight, along.bias, *with_norm(mix, norm))
        yield from (self.last.weight, self.last.bias)


# ------------------------------------------------------------------ teaching


def varied(bands, rng):
    """The same as another voice might say it, in another room."""
    if rng.random() < 0.8:  # a longer or a shorter throat
        at = np.clip(np.arange(BANDS) * rng.uniform(0.86, 1.16), 0, BANDS - 1)
        low = at.astype(int)
        share = at - low
        bands = bands[:, low] * (1 - share) + bands[:, np.minimum(low + 1, BANDS - 1)] * share
    if rng.random() < 0.6:  # a noise
        bands = np.logaddexp(bands, bands.max() - rng.uniform(6, 14) + rng.normal(0, 0.5, bands.shape))
    waves = (rng.normal(0, 0.8) * np.cos(np.pi * k * (np.arange(BANDS) + 0.5) / BANDS) for k in range(1, 5))
    bands = without_colour(bands + sum(waves) * min(1, rng.random() * 1.5))
    if rng.random() < 0.4:  # some bands are missing
        first = rng.integers(0, 36)
        bands[:, first : first + rng.integers(1, 7)] = 0
    return bands


LENGTH, BATCH = 400, 32


def batches(taught, rng):
    order = list(range(len(taught)))
    random.shuffle(order)
    values, wanted = [], []
    for at in order:
        bands, answer = taught[at]
        bands = varied(bands, rng)
        for start in range(rng.integers(0, 80), max(len(bands) - 60, 1), LENGTH):
            piece, sounds = bands[start : start + LENGTH], answer[start : start + LENGTH]
            missing = LENGTH - len(piece)
            values.append(np.pad(piece, ((0, missing), (0, 0))))
            wanted.append(np.pad(sounds, (0, missing), constant_values=UNKNOWN))
            if len(values) == BATCH:
                yield torch.tensor(np.stack(values)).transpose(1, 2), torch.tensor(np.stack(wanted))
                values, wanted = [], []


def teach(taught, rounds):
    rng = np.random.default_rng(1)
    network = Network()
    steps = rounds * sum(max(1, len(bands) // LENGTH) for bands, _ in taught) // BATCH
    learn = torch.optim.AdamW(network.parameters(), 3e-3, weight_decay=1e-2)
    pace = torch.optim.lr_scheduler.OneCycleLR(learn, 4e-3, total_steps=int(steps * 1.3) + 10)
    wrong = nn.CrossEntropyLoss(ignore_index=UNKNOWN, label_smoothing=0.05)
    for round_ in range(rounds):
        right = seen = 0
        for values, wanted in batches(taught, rng):
            out = network(values)
            learn.zero_grad()
            wrong(out, wanted).backward()
            nn.utils.clip_grad_norm_(network.parameters(), 1.0)
            learn.step()
            if pace.last_epoch < pace.total_steps - 1:
                pace.step()
            known = wanted != UNKNOWN
            right += ((out.argmax(1) == wanted) & known).sum().item()
            seen += known.sum().item()
        print(f"round {round_ + 1}: {right / seen:.1%} of the steps right", flush=True)
    return network.eval()


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("folders", nargs="+")
    ask.add_argument("--out", required=True)
    ask.add_argument("--rounds", type=int, default=40)
    ask.add_argument("--golden")
    given = ask.parse_args()
    torch.manual_seed(1)
    random.seed(1)

    taught, count = [], np.zeros(len(SOUNDS) + 1)
    for folder in given.folders:
        for said in read(folder):
            bands = loudness(said["sound"])
            answer = answers(said, bands)
            count += np.bincount(answer[answer >= 0], minlength=len(count))
            taught.append((bands, answer))
    print(f"{len(taught)} sentences, {sum(len(bands) for bands, _ in taught) / 360_000:.1f} hours", flush=True)
    network = teach(taught, given.rounds)

    common = np.log((count + 50) / (count + 50).sum())
    with torch.no_grad():
        numbers = [part.reshape(-1).numpy() for part in network.numbers()] + [common]
        numbers = np.concatenate(numbers).astype("<f2")
        numbers.tofile(given.out)
        print(f"{len(numbers)} numbers")
        if given.golden:
            # A second of made-up sound, and how well each sound fits at some of its steps.
            sound = np.sin(np.cumsum(0.02 + 0.3 * np.abs(np.sin(np.arange(RATE) / 2500)))).astype(np.float32) * 0.3
            bands = without_colour(loudness(sound))
            fits = torch.log_softmax(network(torch.tensor(bands.T[None])), 1)[0].T.numpy() - common
            steps = {str(step): [round(float(value), 3) for value in fits[step]] for step in (0, 25, 50, 75, 100)}
            pathlib.Path(given.golden).write_text(json.dumps(steps) + "\n")


if __name__ == "__main__":
    main()
