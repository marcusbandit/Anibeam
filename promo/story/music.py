#!/usr/bin/env python3
"""The tune and the noises: a kalimba, a soft bass and a felt-covered piano, all made from sines.

usage: music.py <out.wav>"""
import functools, pathlib, sys, wave

import numpy as np
from scipy.signal import butter, sosfilt

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import timeline as T

SR = 48000
N = int(T.LENGTH * SR)
BEAT = .6 / 1.0            # 100 to the minute
rng = np.random.default_rng(7)


def hz(m): return 440 * 2 ** ((m - 69) / 12)
def time(seconds): return np.arange(int(seconds * SR)) / SR
def low(x, f): return sosfilt(butter(2, f, "low", fs=SR, output="sos"), x)
def high(x, f): return sosfilt(butter(2, f, "high", fs=SR, output="sos"), x)


def put(bus, at, sound, gain=1.0, pan=0.0):
    i = int(at * SR)
    if i < 0 or i >= N: return
    s = sound[: N - i] * gain
    bus[i:i + len(s), 0] += s * np.cos((pan + 1) * np.pi / 4); bus[i:i + len(s), 1] += s * np.sin((pan + 1) * np.pi / 4)


@functools.cache
def kalimba(m, long=1.3):
    t = time(long); f = hz(m)
    s = np.sin(2 * np.pi * f * t) * np.exp(-t * 4.2) + .28 * np.sin(2 * np.pi * f * 2.76 * t) * np.exp(-t * 16) + .1 * np.sin(2 * np.pi * f * 5.4 * t) * np.exp(-t * 34)
    return s * np.minimum(1, t / .002)


@functools.cache
def felt(m, long=2.6):
    t = time(long); f = hz(m)
    s = sum(np.sin(2 * np.pi * f * k * (1 + .0004 * k * k) * t) * np.exp(-t * (1.1 + .9 * k)) / k ** 1.9 for k in range(1, 7))
    return s * np.minimum(1, t / .012) * np.minimum(1, (long - t) / .2)


@functools.cache
def bass(m, long=1.1):
    t = time(long); return (np.sin(2 * np.pi * hz(m) * t) + .25 * np.sin(4 * np.pi * hz(m) * t)) * np.minimum(1, t / .015) * np.exp(-t * 2.4)


@functools.cache
def shaker(n): t = time(.07); return high(np.random.default_rng(n).normal(size=len(t)), 6500) * np.exp(-t * 60) * np.minimum(1, t / .008)


def pop(m, up=1.0):
    """A small round drop: a note that bends."""
    t = time(.16); f = hz(m) * (1 + up * .5 * np.exp(-t * 38)); return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 26) * np.minimum(1, t / .002)


def rustle(seconds, f): t = time(seconds); return low(high(rng.normal(size=len(t)), f), f * 4) * np.sin(np.pi * t / seconds) ** 2


# F, C, D minor, B flat; then G minor for a turn
CHORDS = [(41, (65, 69, 72, 77)), (36, (64, 67, 72, 76)), (38, (62, 65, 69, 74)), (34, (62, 65, 70, 74)), (41, (65, 69, 72, 77)), (36, (64, 67, 72, 79)), (43, (62, 67, 70, 74)), (36, (64, 67, 70, 76))]
STEPS = [0, 2, 1, 3, 2, 1, 3, 2]
TUNE = {0: [(0, 77), (1.5, 76), (2, 72)], 1: [(0, 74), (1, 72), (2.5, 67)], 2: [(0, 69), (1.5, 72), (2, 74)], 3: [(0, 77), (2, 74)], 4: [(0, 81), (1.5, 79), (2, 77)], 5: [(0, 79), (1, 76), (2.5, 72)], 6: [(0, 74), (1.5, 77), (2, 79)], 7: [(0, 76), (2, 72)]}


def score():
    """A lopsided pluck while the folder is a mess; the tune only starts when Anibeam does."""
    bus = np.zeros((N, 2)); bar = 4 * BEAT
    for k in range(int((T.MEET - .5) / BEAT)):
        put(bus, .2 + k * BEAT + (.05 if k % 2 else 0), kalimba((62, 65, 61, 68)[k % 4] - (12 if k % 4 == 0 else 0)), .09 if k % 2 == 0 else .06, .3 * np.sin(k * 1.7))
        if k % 4 == 0: put(bus, .2 + k * BEAT, bass((38, 38, 34, 33)[k // 4 % 4]), .13)
    for start in (T.MEET, T.END):
        for i, m in enumerate((41, 53, 60, 65, 69, 72, 77, 81)): put(bus, start + i * .035, felt(m, 5.5 if start == T.END else 3.0), .15, -.4 + i * .1); put(bus, start + i * .035, kalimba(m + 12, 2.5), .05, .4 - i * .1)
    for b in range(int(round((T.END - T.MEET) / bar))):
        at = T.MEET + b * bar; root, chord = CHORDS[b % 8]
        night = T.PLAY - .3 <= at < T.REMEMBER - 1.2; still = T.PAUSED - .1, T.RESUMED - .05
        for m in chord[:3]: put(bus, at, felt(m - 12), .085, -.2)
        for k, q in enumerate(STEPS):
            when = at + k * BEAT / 2 + (.018 if k % 2 else 0)
            if not still[0] < when < still[1]: put(bus, when, kalimba(chord[q] + (0 if night else 12 * (k in (3, 6)))), (.05 if night else .08) * (1 if k % 2 == 0 else .7), .35 * np.sin(k * 2.1))
            if not night and not still[0] < when < still[1]: put(bus, at + k * BEAT / 2, shaker(k), .05 if k % 2 else .025, .3)
        for k in (0, 2.5) if not night else (0,):
            if not still[0] < at + k * BEAT < still[1]: put(bus, at + k * BEAT, bass(root), .24)
        if b and not night:
            for k, m in TUNE[b % 8]:
                if not still[0] < at + k * BEAT < still[1]: put(bus, at + k * BEAT, kalimba(m + 12, 1.8), .085, .1)
    for i, m in enumerate((77, 81, 84, 89)): put(bus, T.END + 2.2 + i * .3, kalimba(m, 2.5), .08, .2)
    return bus


def noises():
    bus = np.zeros((N, 2))
    put(bus, .25, rustle(1.0, 1800), .06)
    for i, t in enumerate(T.DROPS): put(bus, t, pop(57 + [0, 3, 5, 7, 10, 12, 15, 17][i]), .22, (-.3, .3)[i % 2]); put(bus, t - .02, rustle(.16, 2200), .08)
    if T.SLID: put(bus, T.DROPS[5] + .1, rustle(.6, 1500), .08, .3); put(bus, T.SLID, pop(47), .2, .3)
    for i, t in enumerate(T.POKES): put(bus, t - .05, rustle(.22, 2000), .09); put(bus, t + .1, pop((64, 63, 58)[i], -.6), .22, (.3, -.3, .1)[i])
    for t in (T.MEET, T.END): put(bus, t - .38, rustle(.6, 900), .14); put(bus, t + .15, pop(48, 2), .32)
    put(bus, T.NAME, pop(60, 1.5), .22)
    put(bus, T.OPEN, rustle(.7, 1100), .1); put(bus, T.OPEN + .75, pop(53, 2), .25)
    for i, t in enumerate(T.LANDS): put(bus, t - .5, rustle(.3, 1800), .05, -.4); put(bus, t, kalimba((77, 79, 81, 84, 86, 89, 91, 93)[i]), .11, -.45 + .3 * (i % 4))
    for t in (T.PICK, T.SKIPPED - .1, T.PAUSED, T.RESUMED, T.SWITCHED): put(bus, t, pop(76), .2)
    put(bus, T.PICK + .1, rustle(.7, 500), .14); put(bus, T.SKIPPED, rustle(.45, 1100), .1)
    for i in range(7): put(bus, T.SKIPPED + i * .055, kalimba(74 + 2 * i), .05)
    pour = rustle(1.6, 700); put(bus, T.SKIPPED + .9, pour * (1 + .5 * np.sin(2 * np.pi * 13 * time(1.6))), .035)
    put(bus, T.TICK, kalimba(84), .16); put(bus, T.TICK + .09, kalimba(89), .16)
    for i, t in enumerate(T.LISTS): put(bus, t, kalimba(86 + 3 * i), .13, (-.5, .5)[i])
    for k, t in enumerate(T.JOINED): put(bus, t, pop(60 + 4 * k, 1.5), .2, k - 1); put(bus, t + .05, kalimba(77 + 4 * k), .1, k - 1)
    for k in range(3):      # word goes down the line, and back up it
        put(bus, T.PAUSED + k * T.RUN, kalimba(81 - 5 * k), .16, k - 1); put(bus, T.RESUMED + k * T.RUN, kalimba(72 + 5 * k), .16, 1 - k)
        for n in range(3): put(bus, T.RESUMED + .85 + n * .16 + k * .05, pop(72 + 4 * n + k, .6), .11, (k - 1) * .7)
    for k in (0, 1): put(bus, T.SHARE + .35 + k * .13, pop(57 + 5 * k), .16, k * .7)
    for t, m in ((T.SWITCHED + .15, 77), (T.PASSED + .1, 81), (T.HOST + .1, 84)):
        put(bus, t - .4, rustle(.4, 1300), .07); put(bus, t, pop(m - 24, 2), .24)
        for i in range(3): put(bus, t + .1 + i * .12, kalimba(m + (0, 4, 7)[i]), .1, (i - 1) * .6)
    if T.CAST:
        put(bus, T.CAST, pop(76), .2); put(bus, T.CAST + .15, rustle(.9, 900), .12, .3); put(bus, T.ONTV, pop(53, 2), .24, .4)
        for i, m in enumerate((72, 77, 81, 84)): put(bus, T.ONTV + i * .1, kalimba(m, 1.8), .1, i * .25)
    return bus


def room(x, wet=.16):
    """A small wooden one."""
    t = time(1.1); n = int(2 ** np.ceil(np.log2(N + len(t)))); out = x.copy()
    for ch in (0, 1):
        ir = low(np.random.default_rng(40 + ch).normal(size=len(t)), 4200) * np.exp(-t * 6.5); ir /= np.sqrt((ir ** 2).sum())
        out[:, ch] += wet * np.fft.irfft(np.fft.rfft(x[:, ch], n) * np.fft.rfft(ir, n), n)[:N]
    return out


def main():
    mix = room(score() + noises()); fade = int(1.6 * SR); mix[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 1.5
    mix = np.tanh(mix / np.abs(mix).max() * 1.5); mix *= .84 / np.abs(mix).max()
    with wave.open(sys.argv[1], "wb") as w: w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((mix * 32767).astype("<i2").tobytes())


if __name__ == "__main__": main()
