#!/usr/bin/env python3
"""Cloister's placeholder celebration sounds, synthesised from sine partials and a little
seeded noise with Python's standard library only. Run it from anywhere to regenerate the
.wav files next to it; the output is deterministic. See ORIGIN.txt.

    python3 desktop/crates/cloister-app/assets/sounds/generate.py
"""

import math
import random
import struct
import wave
from pathlib import Path

RATE = 16_000
PEAK = 0.35
HERE = Path(__file__).resolve().parent


def bell(freq, start, length, decay, partials=((1, 1.0), (2.0, 0.35), (3.01, 0.12))):
    def at(t):
        t -= start
        if t < 0 or t > length:
            return 0.0
        attack = min(1.0, t / 0.006)
        return attack * math.exp(-t / decay) * sum(
            a * math.sin(2 * math.pi * freq * m * t) for m, a in partials
        )

    return at


def stone(rng):
    noise = [rng.uniform(-1, 1) for _ in range(int(RATE * 0.05))]

    def at(t):
        # A low knock whose pitch falls as it settles, over a short gritty scrape.
        f = 90 + 70 * math.exp(-t / 0.05)
        body = math.exp(-t / 0.11) * math.sin(2 * math.pi * f * t)
        i = int(t * RATE)
        grit = noise[i] * math.exp(-t / 0.012) * 0.4 if i < len(noise) else 0.0
        return body + grit

    return at


def render(name, seconds, voices):
    n = int(RATE * seconds)
    samples = [sum(v(i / RATE) for v in voices) for i in range(n)]
    top = max(abs(s) for s in samples) or 1.0
    fade = int(RATE * 0.05)
    frames = bytearray()
    for i, s in enumerate(samples):
        tail = min(1.0, (n - i) / fade)
        frames += struct.pack("<h", int(32767 * PEAK * tail * s / top))
    with wave.open(str(HERE / f"{name}.wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(bytes(frames))


def main():
    rng = random.Random(36)
    render("stone_settles", 0.5, [stone(rng)])
    render("shutdown_bell", 1.6, [bell(587.33, 0.0, 1.6, 0.45)])
    # Three slow, soft notes rising: G4, B4, D5.
    render(
        "look_back",
        1.5,
        [
            bell(f, 0.32 * i, 1.5, 0.3, ((1, 1.0), (2.0, 0.2)))
            for i, f in enumerate((392.0, 493.88, 587.33))
        ],
    )
    # A rarer chime: C5, E5, G5, C6 in turn, ringing longer.
    render(
        "milestone_chime",
        2.0,
        [bell(f, 0.12 * i, 2.0, 0.6) for i, f in enumerate((523.25, 659.25, 783.99, 1046.5))],
    )


if __name__ == "__main__":
    main()
