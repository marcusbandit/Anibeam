#!/usr/bin/env python3
"""The score and the sound effects, synthesised from nothing. No samples, so no licences.

usage: music.py <out.wav>
"""
import functools
import sys
import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, fftconvolve, sosfilt

import timeline as T

SR = 48000
N = int(T.LENGTH * SR)
rng = np.random.default_rng(7)
dry = np.zeros((N, 2))      # straight to the mix
wet = np.zeros((N, 2))      # through the reverb
ducked = np.zeros((N, 2))   # pumped by the kick


def hz(midi):
    return 440 * 2 ** ((midi - 69) / 12)


def filt(x, kind, freq, order=2):
    return sosfilt(butter(order, freq, kind, fs=SR, output="sos"), x, axis=0)


def add(bus, at, sound, gain=1.0, pan=0.0):
    """Mix a mono or stereo sound in at a time; pan runs from -1 to 1."""
    i = int(at * SR)
    if sound.ndim == 1:
        a = (pan + 1) * np.pi / 4
        sound = np.stack([sound * np.cos(a), sound * np.sin(a)], 1) * 1.2
    if i < 0:
        sound, i = sound[-i:], 0
    n = min(len(sound), N - i)
    if n > 0:
        bus[i:i + n] += sound[:n] * gain


def env(n, attack, decay, power=1.0):
    t = np.arange(n) / SR
    return np.minimum(t / attack, 1) * np.exp(-np.maximum(t - attack, 0) / decay) ** power


@functools.cache
def saw(freq, n, phase=0.0):
    """A band-limited saw, summed from its own partials."""
    t = np.arange(n) / SR
    out = np.zeros(n)
    for k in range(1, min(40, int(9000 / freq)) + 1):
        out += np.sin(2 * np.pi * k * (freq * t + phase)) / k
    return out * 0.6


# D minor: i, VI, III, VII. Each bar is one chord: bass, then the voicing over it.
CHORDS = [(38, (57, 60, 64, 65, 69)), (34, (57, 58, 62, 65, 70)),
          (41, (57, 60, 64, 67, 72)), (36, (55, 60, 62, 64, 67))]


@functools.cache
def pad(notes, seconds, cutoff):
    n = int((seconds + 1.2) * SR)
    out = np.zeros((n, 2))
    for m in notes:
        for d, side in ((-.07, 0), (.07, 1), (0, 0), (.03, 1)):
            out[:, side] += saw(hz(m + d), n, rng.random())
    e = np.interp(np.arange(n) / SR, [0, .35, seconds, seconds + 1.2], [0, 1, .85, 0])
    return filt(out * e[:, None], "low", cutoff) / len(notes)


@functools.cache
def pluck(m, bright=1.0, length=.5):
    n = int(length * SR)
    t = np.arange(n) / SR
    f = hz(m)
    mod = np.sin(2 * np.pi * f * 2 * t) * 1.8 * bright * np.exp(-t / .05)
    return np.sin(2 * np.pi * f * t + mod) * env(n, .002, .13)


@functools.cache
def bell(m, length=1.8):
    n = int(length * SR)
    t = np.arange(n) / SR
    f = hz(m)
    return (np.sin(2 * np.pi * f * t + 1.1 * np.sin(2 * np.pi * f * 3.5 * t) * np.exp(-t / .2))
            * env(n, .003, .45))


def kick():
    n = int(.4 * SR)
    t = np.arange(n) / SR
    phase = 2 * np.pi * np.cumsum(47 + 130 * np.exp(-t / .022)) / SR
    return np.tanh(np.sin(phase) * 1.5) * env(n, .001, .13) + filt(rng.standard_normal(n), "high", 3000) * env(n, .0005, .004) * .25


def clap():
    n = int(.35 * SR)
    e = sum(np.where(np.arange(n) >= int(d * SR), np.exp(-np.maximum(np.arange(n) / SR - d, 0) / w), 0)
            for d, w in ((0, .008), (.011, .008), (.022, .075)))
    return filt(rng.standard_normal(n) * e, "band", [900, 5200]) * .7


@functools.cache
def hat(decay):
    n = int(.25 * SR)
    return filt(rng.standard_normal(n), "high", 7500) * env(n, .001, decay)


def sweep(seconds, up=True):
    """Filtered noise that rises into a cut, or falls away after one."""
    n = int(seconds * SR)
    x = rng.standard_normal((n, 2))
    lo, hi = filt(x, "low", 700), filt(x, "band", [1500, 9000])
    p = np.linspace(0, 1, n)[:, None]
    p = p if up else 1 - p
    return (lo * (1 - p) * .5 + hi * p) * p ** 2.2


def whoosh(seconds=.7):
    n = int(seconds * SR)
    x = filt(rng.standard_normal((n, 2)), "band", [350, 2600])
    p = np.linspace(0, 1, n)
    e = np.sin(np.pi * p ** .8) ** 3
    x[:, 0] *= e * (1 - .6 * p)
    x[:, 1] *= e * (.4 + .6 * p)
    return x


def boom():
    n = int(2.6 * SR)
    t = np.arange(n) / SR
    low = np.sin(2 * np.pi * np.cumsum(38 + 45 * np.exp(-t / .09)) / SR) * env(n, .002, .7)
    return low + filt(rng.standard_normal(n), "low", 900) * env(n, .001, .22) * .5


def click():
    n = int(.06 * SR)
    t = np.arange(n) / SR
    return (np.sin(2 * np.pi * 1900 * t) * env(n, .0005, .006)
            + np.sin(2 * np.pi * 620 * t) * env(n, .0005, .012)) * .8


def score():
    bars = int(T.LENGTH / T.BAR)
    k, c = kick(), clap()
    kicks = []
    # Where the drums play: from the drop to the player, then themes and words at full strength
    full = lambda t: T.LIBRARY <= t < T.PLAYER or T.THEMES <= t < T.END
    half = lambda t: T.SERIES + T.BAR <= t < T.THEMES
    for b in range(bars):
        at = b * T.BAR
        root, notes = CHORDS[b % 4]
        tail = at >= T.END
        quiet = at < T.LIBRARY or tail
        inside = T.PLAYER <= at < T.SERIES          # heard from the next room while the film plays
        level = .30 if quiet else .16 if inside else .27
        add(wet if quiet else ducked, at, pad(notes, T.BAR, 900 if at < T.GATHER else 1500 if quiet else 520 if inside else 2100), level)

        if not quiet:
            for s in range(8):
                if inside and s % 4:
                    continue
                n = int(.24 * SR)
                f = hz(root + (12 if s in (3, 6) and not inside else 0))
                x = np.sin(2 * np.pi * f * np.arange(n) / SR) + saw(f, n) * .35
                add(ducked, at + s * .25, filt(x, "low", 480) * env(n, .004, .16), .34 if not inside else .18)
        elif at >= T.GATHER and at < T.LIBRARY or at in (T.END, T.END + T.BAR, T.END + 2 * T.BAR):
            n = int(1.9 * SR)
            add(dry, at, np.sin(2 * np.pi * hz(root) * np.arange(n) / SR) * env(n, .02, .7), .30)

        # The arpeggio: sixteenths climbing the chord, brighter as the film goes on
        order = [0, 2, 4, 1, 3, 4, 2, 3, 1, 4, 3, 2, 4, 1, 3, 4]
        for s in range(16):
            t = at + s * .125
            if inside or t >= T.CREDITS + 4 or (t < T.GATHER and s % 2) or (tail and s % 2) or t < 1:
                continue
            m = notes[order[s]] + (12 if at >= T.THEMES and not tail and s % 4 == 2 else 0)
            v = (.11 if quiet else .13) * (1 if s % 4 == 0 else .7)
            p = pluck(m + 12, .5 if quiet else 1.0)
            pan = .55 * np.sin(s * 2.4)
            add(wet, t, p, v, pan)
            add(wet, t + .375, p, v * .35, -pan)     # dotted eighth echo, on the other side
            add(wet, t + .75, p, v * .15, pan)

        for beat in range(4):
            t = at + beat * T.BEAT
            if full(t) or half(t) and beat % 2 == 0:
                kicks.append(t)
                add(dry, t, k, .62)
            if (full(t) and beat % 2 == 1) or (half(t) and beat == 3):
                add(dry, t, c, .30)
                add(wet, t, c, .12)
            if full(t) or half(t):
                add(dry, t + .25, hat(.05), .13, .2)
                for q in (.125, .375):
                    add(dry, t + q, hat(.018), .06, -.25)

    # A tune over the themes and words, answered at the end
    tune = [(0, 77), (.75, 76), (1.5, 72), (2, 74), (3.5, 69), (4, 72), (4.75, 76), (5.5, 77), (6, 79), (7.25, 76)]
    for start in (T.THEMES, T.WORDS - (T.WORDS - T.THEMES) % 8):
        for t, m in tune:
            if start + t < T.END:
                add(wet, start + t, bell(m), .13, .15)
    for t, m in ((0, 77), (.5, 81), (1, 84), (2, 82), (3, 81), (4, 77)):
        add(wet, T.END + t, bell(m, 3), .15, -.1)

    # The kick pushes everything else down for a moment
    duck = np.ones(N)
    shape = 1 - .62 * np.exp(-np.arange(int(.4 * SR)) / SR / .11)
    for t in kicks:
        i = int(t * SR)
        duck[i:i + len(shape)] = np.minimum(duck[i:i + len(shape)], shape[:N - i])
    return duck[:, None]


def effects():
    # Names ticking past, faster and faster
    t, gap = .35, .19
    while t < T.GATHER:
        add(dry, t, click(), .10 + .05 * rng.random(), rng.uniform(-.7, .7))
        t, gap = t + gap, max(.055, gap * .955)
    for i in range(24):                                 # and turning over into posters
        add(wet, T.GATHER + .15 + i * .085, pluck([62, 65, 69, 72, 74, 77, 81][i % 7] + 12, .3, .3), .06, rng.uniform(-.8, .8))
    for at, long in ((T.LIBRARY, 2.6), (T.THEMES, 2.0), (T.END, 1.6)):
        add(dry, at - long, sweep(long), .13)
        add(dry, at, sweep(1.6, up=False), .10)
    for at, g in ((T.LIBRARY, .55), (T.THEMES, .5), (T.END, .55), (T.PLAYER, .4)):
        add(dry, at, boom(), g)
        add(wet, at, boom(), g * .15)
    for at in (T.HOME, T.PLAYER, T.SERIES, T.TOGETHER, T.WORDS):
        add(dry, at - .4, whoosh(), .20)
    for at in T.CLICKS:
        add(dry, at, click(), .5)
    for i, at in enumerate(T.CUBES):
        add(wet, at, bell([74, 77, 81, 86][i], 1.2), .20)
    for i, at in enumerate(T.JOIN):
        add(wet, at, bell(81 + i * 3, 1.0), .16)
        add(wet, at + .09, bell(86 + i * 3, 1.0), .12)


def reverb(x):
    n = int(2.4 * SR)
    ir = rng.standard_normal((n, 2)) * np.exp(-np.arange(n) / SR / .5)[:, None]
    ir = filt(filt(ir, "low", 5200), "high", 220)
    ir /= np.sqrt((ir ** 2).sum(0))
    pre = int(.018 * SR)
    out = np.stack([fftconvolve(x[:, c], ir[:, c])[:N] for c in (0, 1)], 1)
    return np.concatenate([np.zeros((pre, 2)), out[:-pre]])


def main():
    duck = score()
    effects()
    mix = dry + ducked * duck + wet * .8 + reverb(wet + ducked * .18) * .42 * (.5 + .5 * duck)
    mix = filt(mix, "high", 28)
    t = np.arange(N) / SR
    mix *= np.interp(t, [0, .4, T.LENGTH - 3.5, T.LENGTH - .15, T.LENGTH], [0, 1, 1, 0, 0])[:, None]
    mix = np.tanh(mix / np.abs(mix).max() * 1.7) / np.tanh(1.7) * .84
    wavfile.write(sys.argv[1], SR, (mix * 32767).astype(np.int16))


if __name__ == "__main__":
    main()
