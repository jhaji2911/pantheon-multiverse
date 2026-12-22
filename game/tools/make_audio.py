#!/usr/bin/env python3
"""Makes every sound in the game from maths. Needs numpy and ffmpeg.

    python3 tools/make_audio.py        writes godot/audio/*.ogg

Loops are built in a circle, so their ends meet without a click.
"""
import os
import subprocess

import numpy as np

R = 44100
OUT = os.path.join(os.path.dirname(__file__), "..", "godot", "audio")
rng = np.random.default_rng(7)


def t(sec):
    return np.arange(int(R * sec)) / R


def noise(n, lo, hi, tilt=0.0):
    """Noise between two frequencies that repeats perfectly every n samples."""
    f = np.fft.rfftfreq(n, 1 / R)
    a = np.where((f > lo) & (f < hi), 1.0, 0.0)
    a[1:] *= f[1:] ** tilt
    k = a * np.exp(2j * np.pi * rng.random(len(f)))
    x = np.fft.irfft(k, n)
    return x / (np.abs(x).max() + 1e-9)


def swell(n, times, depth):
    """A slow rise and fall that also repeats."""
    p = np.arange(n) / n * 2 * np.pi
    s = sum(np.sin(p * k + rng.random() * 6.28) for k in range(1, times + 1))
    return 1 - depth + depth * (0.5 + 0.5 * s / np.abs(s).max())


def env(n, attack, release):
    e = np.ones(n)
    a, r = max(1, int(attack * R)), max(1, int(release * R))
    e[:a] = np.linspace(0, 1, a)
    e[-r:] *= np.linspace(1, 0, r) ** 2
    return e


def put(track, sound, at):
    """Mix a sound in at a time in seconds, wrapping past the end."""
    i = (int(at * R) + np.arange(sound.shape[-1])) % track.shape[-1]
    track[..., i] += sound


def glide(freqs, sec):
    f = np.interp(np.linspace(0, 1, int(R * sec)), np.linspace(0, 1, len(freqs)), freqs)
    return np.sin(2 * np.pi * np.cumsum(f) / R)


def bell(f, sec, parts=((1, 1.0), (2.0, 0.35), (3.01, 0.18), (4.2, 0.08))):
    x = t(sec)
    return sum(a * np.sin(2 * np.pi * f * m * x) * np.exp(-x * (3 + m * 1.6) / sec * 1.4) for m, a in parts)


def room(x, sec=0.9, wet=0.3):
    """A short soft reverb."""
    n = int(R * sec)
    ir = rng.standard_normal(n) * np.exp(-np.arange(n) / R * 6 / sec)
    m = len(x) + n
    y = np.fft.irfft(np.fft.rfft(x, m) * np.fft.rfft(ir, m), m)
    y /= np.abs(y).max() + 1e-9
    out = np.zeros(m)
    out[: len(x)] = x
    return out * (1 - wet) + y * wet * np.abs(x).max()


def save(name, x, peak=0.7, q=4):
    x = np.atleast_2d(x)
    x = x / (np.abs(x).max() + 1e-9) * peak
    raw = (np.clip(x.T, -1, 1) * 32767).astype("<i2").tobytes()
    path = os.path.join(OUT, name + ".ogg")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(R), "-ac", str(x.shape[0]), "-i", "-",
                    "-c:a", "libvorbis", "-q:a", str(q), "-bitexact", path], input=raw, check=True)
    print(f"{name:14} {x.shape[1] / R:5.1f} s {os.path.getsize(path) // 1024:4} KB")


# Loops

def day():
    n = int(R * 24)
    x = np.stack([noise(n, 90, 900, -0.8) * swell(n, 5, 0.6) * 0.22 for _ in range(2)])
    for _ in range(26):
        f = rng.uniform(2100, 4300)
        pan, at = rng.random(), rng.random() * 24
        for k in range(rng.integers(2, 6)):
            c = glide([f, f * rng.uniform(1.05, 1.35), f * rng.uniform(0.8, 1.05)], rng.uniform(0.05, 0.13))
            c *= env(len(c), 0.01, 0.04) * rng.uniform(0.05, 0.16)
            put(x, np.stack([c * (1 - pan), c * pan]), at + k * rng.uniform(0.11, 0.17))
    save("day", x, 0.5)


def night():
    n = int(R * 20)
    x = np.stack([noise(n, 60, 420, -0.6) * swell(n, 4, 0.5) * 0.2 for _ in range(2)])
    p = np.arange(n) / R
    for f, rate, pan, a in [(4100, 13.0, 0.2, 0.05), (4550, 15.5, 0.8, 0.04), (3700, 11.0, 0.55, 0.035)]:
        chirp = np.sin(2 * np.pi * f * p) * np.clip(np.sin(2 * np.pi * rate * p), 0, 1) ** 2
        chirp *= (np.sin(2 * np.pi * p * round(20 * 0.55) / 20) > -0.2) * swell(n, 6, 0.8)
        x += np.stack([chirp * (1 - pan), chirp * pan]) * a
    for _ in range(5):
        c = glide([330, 392, 330], 0.7) * env(int(R * 0.7), 0.15, 0.4) * 0.09
        pan, at = rng.random(), rng.random() * 20
        put(x, np.stack([c * (1 - pan), c * pan]), at)
        put(x, np.stack([c * (1 - pan), c * pan]) * 0.8, at + 0.9)
    save("night", x, 0.45)


def water():
    n = int(R * 16)
    x = np.stack([noise(n, 120, 2600, -0.7) * swell(n, 3, 0.75) + noise(n, 1500, 7000, -0.4) * swell(n, 4, 0.9) * 0.18 for _ in range(2)])
    save("water", x, 0.5)


def rain():
    n = int(R * 12)
    x = np.stack([noise(n, 700, 11000, -0.35) * 0.5 + noise(n, 100, 500, -0.5) * 0.18 for _ in range(2)])
    for _ in range(700):
        d = glide([rng.uniform(1500, 5200), rng.uniform(900, 2000)], 0.02) * env(int(R * 0.02), 0.001, 0.015) * rng.uniform(0.05, 0.3)
        pan = rng.random()
        put(x, np.stack([d * (1 - pan), d * pan]), rng.random() * 12)
    save("rain", x, 0.5)


def pad(name, chords, sec, dark):
    n = int(R * sec)
    x = np.zeros((2, n))
    each = sec / len(chords)
    for c, chord in enumerate(chords):
        for f in chord:
            for side in range(2):
                length = each * 1.7
                p = t(length)
                w = sum(np.sin(2 * np.pi * f * (1 + d) * p + rng.random() * 6.28) / 3 for d in (-0.0021, 0.0004, 0.0026))
                w += dark * 0.4 * np.sin(2 * np.pi * f * 2 * p + 0.4 * np.sin(2 * np.pi * 0.21 * p))
                w *= np.sin(np.pi * np.arange(len(p)) / len(p)) ** 1.4 / len(chord)
                full = np.zeros((2, len(p)))
                full[side] = w
                put(x, full, c * each - each * 0.35)
    save(name, x, 0.5)


# One-shots

def shots():
    save("tap", glide([900, 640], 0.05) * env(int(R * 0.05), 0.002, 0.04), 0.35)
    save("select", room(bell(660, 0.35) + 0.6 * bell(990, 0.35), 0.5, 0.25), 0.4)
    n = int(R * 0.14)
    save("munch", np.concatenate([noise(n, 500, 4200, -0.4) * env(n, 0.004, 0.1), noise(n, 700, 5200, -0.4) * env(n, 0.004, 0.1) * 0.7]), 0.4)
    n = int(R * 0.35)
    save("bite", noise(n, 60, 1800, -0.5) * env(n, 0.002, 0.3) + 0.8 * glide([170, 55], 0.35) * env(n, 0.002, 0.3), 0.75)
    n = int(R * 1.1)
    enter = glide([110, 220, 440], 1.1) * 0.5 + glide([165, 330, 660], 1.1) * 0.3 + noise(n, 300, 5000, -0.5) * 0.25
    save("enter", room(enter * np.linspace(0.05, 1, n) ** 1.5 * env(n, 0.05, 0.25), 1.2, 0.4), 0.6)
    leave = glide([440, 220, 130], 0.9) * 0.6 + glide([660, 330, 196], 0.9) * 0.3
    save("leave", room(leave * env(len(leave), 0.02, 0.7), 1.2, 0.4), 0.5)
    n = int(R * 2.4)
    up = np.linspace(0, 1, n)
    shift = glide([60, 120, 480, 1500], 2.4) * up**2 * 0.35 + noise(n, 80, 6000, -0.5) * up**3 * 0.9 + glide([45, 40, 38, 36], 2.4) * 0.5
    boom = glide([90, 32], 1.6) * env(int(R * 1.6), 0.003, 1.5) * 1.3 + bell(523, 1.6) * 0.3 + bell(784, 1.6) * 0.2
    save("shift", room(np.concatenate([shift * env(n, 0.1, 0.02), boom]), 1.8, 0.35), 0.8)
    hit = glide([240, 70], 0.8) * env(int(R * 0.8), 0.003, 0.7) + noise(int(R * 0.8), 60, 900, -0.5) * env(int(R * 0.8), 0.003, 0.4)
    save("death", room(hit, 1.6, 0.4), 0.75)
    knell = room(bell(196, 2.8) + 0.7 * bell(233.1, 2.8), 2.0, 0.45)
    save("extinct", knell, 0.65)
    split = np.zeros(int(R * 1.6))
    for k, f in enumerate([392, 494, 587, 740]):
        put(split, bell(f, 1.0) * 0.6, k * 0.09)
    save("split", room(split * env(len(split), 0.001, 0.3), 1.4, 0.4), 0.55)
    beat = np.zeros(int(R * 0.5))
    for at, a in ((0.0, 1.0), (0.17, 0.7)):
        put(beat, glide([72, 42], 0.18) * env(int(R * 0.18), 0.004, 0.15) * a, at)
    save("heart", beat, 0.9)


def calls():
    """One voice for each species."""
    g = glide([520, 780, 640], 0.55) + 0.4 * glide([1040, 1560, 1280], 0.55)
    save("call0", room(g * env(len(g), 0.06, 0.3), 0.8, 0.3), 0.5)
    n = int(R * 0.9)
    growl = np.sign(glide([88, 104, 70], 0.9)) * 0.35 + noise(n, 80, 900, -0.4)
    growl *= (0.65 + 0.35 * np.sin(2 * np.pi * 27 * t(0.9)[:n])) * env(n, 0.08, 0.5)
    save("call1", room(growl, 0.7, 0.2), 0.6)
    ping = np.zeros(int(R * 1.5))
    for k in range(4):
        put(ping, glide([1900, 1500], 0.09) * env(int(R * 0.09), 0.002, 0.08) * 0.55**k, k * 0.24)
    save("call2", room(ping, 1.2, 0.35), 0.5)
    p = t(0.6)
    buzz = sum(np.sin(2 * np.pi * 212 * k * p + 3 * np.sin(2 * np.pi * 9 * p)) / k for k in range(1, 7))
    save("call3", buzz * env(len(p), 0.08, 0.3), 0.35)
    save("call4", room(bell(587, 1.4) * 0.6 + bell(880, 1.4) * 0.35, 1.4, 0.45) * 1.0, 0.45)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    day(); night(); water(); rain()
    pad("music", [(110, 164.8, 220, 277.2), (92.5, 138.6, 220, 277.2), (73.4, 146.8, 220, 293.7), (82.4, 164.8, 207.7, 246.9)], 48, 0.15)
    pad("cosmos", [(55, 82.4, 164.8, 246.9), (49, 98, 146.8, 246.9), (43.65, 87.3, 164.8, 220)], 45, 0.5)
    shots(); calls()
