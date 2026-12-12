#!/usr/bin/env python3
"""Synthesises Voice Join Messages' three chimes, so none is copied from anywhere.

    python3 make_sounds.py

Soft sine partials with a fast attack and an exponential decay, 16-bit mono at
22.05 kHz: a rising pair for a join, a falling pair for a leave, and a step
across for a move.
"""
import math
import pathlib
import struct
import wave

RATE = 22050
HERE = pathlib.Path(__file__).resolve().parent / "sounds"

# name: list of (start s, frequency Hz, length s, loudness)
SOUNDS = {
    "join": [(0.0, 659, 0.20, 0.45), (0.09, 988, 0.32, 0.40)],
    "leave": [(0.0, 988, 0.20, 0.40), (0.09, 659, 0.32, 0.45)],
    "move": [(0.0, 784, 0.16, 0.40), (0.08, 784, 0.16, 0.35), (0.16, 1047, 0.28, 0.40)],
}


def render(notes):
    length = max(start + dur for start, _, dur, _ in notes) + 0.05
    samples = [0.0] * int(length * RATE)
    for start, freq, dur, loud in notes:
        first = int(start * RATE)
        for i in range(int(dur * RATE)):
            t = i / RATE
            envelope = min(1.0, t / 0.006) * math.exp(-t * 6.0 / dur)
            value = math.sin(2 * math.pi * freq * t) + 0.2 * math.sin(6 * math.pi * freq * t)
            samples[first + i] += loud * envelope * value / 1.2
    peak = max(1.0, max(abs(s) for s in samples))
    return b"".join(struct.pack("<h", int(32767 * 0.8 * s / peak)) for s in samples)


HERE.mkdir(exist_ok=True)
for name, notes in SOUNDS.items():
    with wave.open(str(HERE / f"{name}.wav"), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(render(notes))
    print(name)
