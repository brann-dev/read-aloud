"""Time a speech model through sherpa-onnx on the processor, sentence by sentence.

    bench_sherpa.py KIND FOLDER THREADS LABEL [OUT.wav] [SID] [STEPS]

KIND is kokoro, kitten, supertonic or pocket. Prints one JSON line.
"""
import glob
import json
import os
import resource
import sys
import time

import numpy as np
import sherpa_onnx
import soundfile

TEXT = """The lighthouse at the end of the bay had not been lit for forty years, but the town still set its clocks by it.
Every evening at six, somebody would look up at the dark lantern room and say that it was nearly time for supper.
Nobody remembered who had started the habit.
When the harbour board finally voted to sell the tower, in the spring of 1987, the price they asked was 12,500 pounds, which was more than most people in the town earned in a year and less than the roof alone would cost to mend.
A retired schoolteacher bought it.
She had never been inside, and she told the newspaper that she did not intend to live there.
What she wanted, she said, was to climb the stairs once a week and see whether the sea looked any different from the top.
It did, of course.
From the gallery you could see the weather coming an hour before it arrived, and the fishing boats looked like something a child had left on a blue carpet.
She began to keep a notebook: the colour of the water, the direction of the wind, the number of gulls on the rail.
After three years she had filled nineteen of them, and the town, which had laughed at first, had started to ask her whether it would rain on Saturday.
She was right more often than the radio."""


def one(folder: str, pattern: str) -> str:
    found = sorted(glob.glob(os.path.join(folder, pattern)))
    if not found:
        sys.exit(f"nothing matches {pattern} in {folder}")
    return found[0]


def main() -> None:
    kind, folder, threads, label, *rest = sys.argv[1:]
    out_wav = rest[0] if rest and rest[0] != "-" else None
    sid = int(rest[1]) if len(rest) > 1 else 0
    steps = int(rest[2]) if len(rest) > 2 else 5
    sentences = [s.strip() for s in TEXT.split("\n") if s.strip()]

    model = sherpa_onnx.OfflineTtsModelConfig(num_threads=int(threads), provider="cpu", debug=False)
    config = sherpa_onnx.GenerationConfig()
    config.sid = sid
    config.speed = 1.0
    if kind == "kokoro":
        model.kokoro = sherpa_onnx.OfflineTtsKokoroModelConfig(
            model=one(folder, "model*.onnx"), voices=one(folder, "voices.bin"), tokens=one(folder, "tokens.txt"),
            data_dir=os.path.join(folder, "espeak-ng-data"), dict_dir=os.path.join(folder, "dict"),
            lexicon=",".join([one(folder, "lexicon-us-en.txt"), one(folder, "lexicon-zh.txt")]))
    elif kind == "kitten":
        model.kitten = sherpa_onnx.OfflineTtsKittenModelConfig(
            model=one(folder, "model*.onnx"), voices=one(folder, "voices.bin"), tokens=one(folder, "tokens.txt"),
            data_dir=os.path.join(folder, "espeak-ng-data"))
    elif kind == "supertonic":
        model.supertonic = sherpa_onnx.OfflineTtsSupertonicModelConfig(
            duration_predictor=one(folder, "duration_predictor*.onnx"), text_encoder=one(folder, "text_encoder*.onnx"),
            vector_estimator=one(folder, "vector_estimator*.onnx"), vocoder=one(folder, "vocoder*.onnx"),
            tts_json=one(folder, "tts.json"), unicode_indexer=one(folder, "unicode_indexer.bin"),
            voice_style=one(folder, "voice.bin"))
        config.num_steps = steps
        config.extra["lang"] = "en"
    elif kind == "pocket":
        model.pocket = sherpa_onnx.OfflineTtsPocketModelConfig(
            lm_flow=one(folder, "lm_flow*.onnx"), lm_main=one(folder, "lm_main*.onnx"), encoder=one(folder, "encoder*.onnx"),
            decoder=one(folder, "decoder*.onnx"), text_conditioner=one(folder, "text_conditioner*.onnx"),
            vocab_json=one(folder, "vocab.json"), token_scores_json=one(folder, "token_scores.json"))
        reference, rate = soundfile.read(os.environ.get("REFERENCE") or one(folder, "test_wavs/bria.wav"), dtype="float32")
        if reference.ndim > 1:
            reference = reference[:, 0]
        config.reference_audio = reference
        config.reference_sample_rate = rate
        config.num_steps = steps
    else:
        sys.exit(__doc__)

    tts_config = sherpa_onnx.OfflineTtsConfig(model=model, max_num_sentences=1)
    if not tts_config.validate():
        sys.exit("the settings were refused")
    started = time.perf_counter()
    tts = sherpa_onnx.OfflineTts(tts_config)
    load_s = time.perf_counter() - started

    work, audio, worst, pieces, rate = [], [], 0.0, [], 0
    for sentence in sentences:
        started = time.perf_counter()
        result = tts.generate(sentence, config)
        took = time.perf_counter() - started
        samples = np.asarray(result.samples, dtype=np.float32)
        rate = result.sample_rate
        if len(samples) == 0:
            sys.exit(f"no audio for: {sentence}")
        seconds = len(samples) / rate
        work.append(took)
        audio.append(seconds)
        worst = max(worst, took / seconds)
        pieces.append(samples)
    if out_wav:
        soundfile.write(out_wav, np.concatenate(pieces), rate)
    print(json.dumps({
        "label": label, "threads": int(threads), "voices": tts.num_speakers, "sample_rate": rate,
        "load_s": round(load_s, 2), "first_sentence_s": round(work[0], 2), "first_sentence_audio_s": round(audio[0], 1),
        "rtf": round(sum(work) / sum(audio), 3), "rtf_after_first": round(sum(work[1:]) / sum(audio[1:]), 3),
        "worst_sentence_rtf": round(worst, 3), "audio_s": round(sum(audio), 1),
        "peak_rss_mb": round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024),
    }))


main()
