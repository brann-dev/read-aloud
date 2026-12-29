"""Time Kokoro-82M (ONNX) on the processor, sentence by sentence, as a read-aloud app would.

    bench_kokoro.py MODEL.onnx VOICE.bin TOKENIZER.json THREADS LABEL [OUT.wav]

Prints one JSON line: load time, time to the first sentence's audio, real-time factor
(seconds of work per second of speech) over all sentences, the worst sentence, peak memory.
"""
import json
import resource
import sys
import time

import numpy as np
import onnxruntime as ort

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


def main() -> None:
    model_path, voice_path, tokenizer_path, threads, label, *rest = sys.argv[1:]
    out_wav = rest[0] if rest else None

    from kokoro_onnx.tokenizer import Tokenizer  # espeak-ng, for this measurement only

    vocab = json.load(open(tokenizer_path, encoding="utf-8"))["model"]["vocab"]
    phonemizer = Tokenizer()
    sentences = [s.strip() for s in TEXT.split("\n") if s.strip()]
    token_lists = []
    for sentence in sentences:
        phonemes = phonemizer.phonemize(sentence, "en-us")
        token_lists.append([vocab[p] for p in phonemes if p in vocab])
    if "#" in voice_path:
        archive, name = voice_path.split("#")
        voice = np.load(archive)[name].astype(np.float32).reshape(-1, 1, 256)
    else:
        voice = np.fromfile(voice_path, dtype=np.float32).reshape(-1, 1, 256)

    options = ort.SessionOptions()
    options.intra_op_num_threads = int(threads)
    options.inter_op_num_threads = 1
    started = time.perf_counter()
    session = ort.InferenceSession(model_path, options, providers=["CPUExecutionProvider"])
    load_s = time.perf_counter() - started
    names = [i.name for i in session.get_inputs()]
    print("inputs", [(i.name, i.type, i.shape) for i in session.get_inputs()], "outputs", [(o.name, o.shape) for o in session.get_outputs()], file=sys.stderr)

    def speak(tokens: list[int]) -> np.ndarray:
        ids = np.array([[0, *tokens, 0]], dtype=np.int64)
        feeds = {"input_ids": ids, "style": voice[len(tokens)], "speed": np.array([1.0], dtype=np.float32)}
        return session.run(None, {k: v for k, v in feeds.items() if k in names})[0].reshape(-1)

    work, audio, worst, pieces = [], [], 0.0, []
    for tokens in token_lists:
        started = time.perf_counter()
        wave = speak(tokens)
        took = time.perf_counter() - started
        seconds = len(wave) / 24000
        work.append(took)
        audio.append(seconds)
        worst = max(worst, took / seconds)
        pieces.append(wave)
    if out_wav:
        import soundfile

        soundfile.write(out_wav, np.concatenate(pieces), 24000)
    print(json.dumps({
        "label": label,
        "threads": int(threads),
        "load_s": round(load_s, 2),
        "first_sentence_s": round(work[0], 2),
        "first_sentence_audio_s": round(audio[0], 1),
        "rtf": round(sum(work) / sum(audio), 3),
        "rtf_after_first": round(sum(work[1:]) / sum(audio[1:]), 3),
        "worst_sentence_rtf": round(worst, 3),
        "longest_sentence_tokens": max(len(t) for t in token_lists),
        "audio_s": round(sum(audio), 1),
        "peak_rss_mb": round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024),
    }))


main()
