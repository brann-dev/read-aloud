"""Time Phonon (Gradium's ptts runtime) on the processor, sentence by sentence.

    bench_phonon.py THREADS QUANT LABEL [OUT.wav] [VOICE]

Prints one JSON line. The first run downloads the model and the voice.
"""
import inspect
import json
import resource
import sys
import time

import numpy as np
import ptts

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
    threads, quant, label, *rest = sys.argv[1:]
    out_wav = rest[0] if rest and rest[0] != "-" else None
    voice = rest[1] if len(rest) > 1 else None
    sentences = [s.strip() for s in TEXT.split("\n") if s.strip()]

    ptts.set_num_threads(int(threads))
    started = time.perf_counter()
    try:
        tts = ptts.TTS(lang="en", quant=quant, device="cpu")
    except TypeError as error:
        sys.exit(f"TTS() refused the arguments: {error}; {inspect.getdoc(ptts.TTS.__new__)}")
    load_s = time.perf_counter() - started
    rate = tts.sample_rate

    # Time to the first chunk of the first sentence, as a player would hear it.
    started = time.perf_counter()
    stream = tts.stream(sentences[0], voice=voice, seed=1)
    first_chunk = next(iter(stream))
    first_chunk_s = time.perf_counter() - started
    stream.close()

    work, audio, worst, pieces = [], [], 0.0, []
    for sentence in sentences:
        started = time.perf_counter()
        wave = np.asarray(tts.synth(sentence, voice=voice, seed=1), dtype=np.float32)
        took = time.perf_counter() - started
        seconds = len(wave) / rate
        work.append(took)
        audio.append(seconds)
        worst = max(worst, took / seconds)
        pieces.append(wave)
    if out_wav:
        import soundfile

        soundfile.write(out_wav, np.concatenate(pieces), rate)
    print(json.dumps({
        "label": label, "threads": int(threads), "quant": tts.quant, "voices": len(tts.voices),
        "cloning": bool(tts.supports_voice_cloning), "sample_rate": rate, "load_s": round(load_s, 2),
        "first_chunk_s": round(first_chunk_s, 2), "first_chunk_audio_s": round(len(first_chunk) / rate, 2),
        "first_sentence_s": round(work[0], 2), "first_sentence_audio_s": round(audio[0], 1),
        "rtf": round(sum(work) / sum(audio), 3), "worst_sentence_rtf": round(worst, 3),
        "audio_s": round(sum(audio), 1),
        "peak_rss_mb": round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024),
    }))


main()
