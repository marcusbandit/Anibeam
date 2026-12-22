#!/usr/bin/env python3
"""The soundtrack: warm analogue synths, a soft kick and the noises of the things on screen, all synthesised.

usage: music.py <out.wav>      (needs numpy and scipy)"""
import functools, json, pathlib, sys, wave

import numpy as np
from scipy.signal import butter, fftconvolve, sosfilt

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import timeline as T

SR = 48000
N = int(T.LENGTH * SR)
B = T.BEAT
rng = np.random.default_rng(5)


def hz(m): return 440 * 2 ** ((m - 69) / 12)
def secs(s): return np.arange(int(s * SR)) / SR
def low(x, f, n=2): return sosfilt(butter(n, f, "low", fs=SR, output="sos"), x, axis=0)
def high(x, f, n=2): return sosfilt(butter(n, f, "high", fs=SR, output="sos"), x, axis=0)
def band(x, a, b): return sosfilt(butter(2, (a, b), "band", fs=SR, output="sos"), x, axis=0)
def noise(n): return rng.normal(size=n)


def saw(f, n, phase=0.0):
    """A sawtooth without the harsh corner. f may move."""
    step = np.broadcast_to(f / SR, n); p = (np.cumsum(step) + phase) % 1; x = 2 * p - 1
    a = p < step; q = np.where(a, p / step, 0); x = x - np.where(a, 2 * q - q * q - 1, 0)
    a = p > 1 - step; q = np.where(a, (p - 1) / step, 0); return x - np.where(a, q * q + 2 * q + 1, 0)


def put(bus, at, sound, gain=1.0, pan=0.0):
    i = int(at * SR)
    if i < 0 or i >= len(bus): return
    s = sound[:len(bus) - i] * gain
    if s.ndim == 1: s = np.column_stack([s * np.cos((pan + 1) * np.pi / 4), s * np.sin((pan + 1) * np.pi / 4)]) * 1.2
    bus[i:i + len(s)] += s


def swept(x, cut, k=1.25, size=128):
    """A low-pass whose corner follows cut, a few milliseconds at a time."""
    out = np.zeros_like(x); z = np.zeros((1, 2, x.shape[1]))
    for i in range(0, len(x), size):
        g = np.tan(np.pi * min(cut[i], 18000) / SR); d = 1 + k * g + g * g; sos = np.array([[g * g / d, 2 * g * g / d, g * g / d, 1, 2 * (g * g - 1) / d, (1 - k * g + g * g) / d]]); out[i:i + size], z = sosfilt(sos, x[i:i + size], axis=0, zi=z)
    return out


# F, G, A minor, E minor; the last time round it comes home to C
ROUND = [(41, (57, 60, 64, 67)), (43, (59, 62, 64, 69)), (45, (55, 60, 64, 71)), (40, (55, 59, 62, 67))]
HOME = (36, (55, 60, 64, 71))


def chord(notes, seconds, wide=.012):
    """Seven saws a note, spread over the room."""
    n = int(seconds * SR); out = np.zeros((n, 2))
    for m in notes:
        for k, d in enumerate(np.linspace(-1, 1, 7)): s = saw(hz(m) * (1 + d * wide * .5), n, rng.random()); a = (d * .9 + 1) * np.pi / 4; out[:, 0] += s * np.cos(a); out[:, 1] += s * np.sin(a)
    return out / len(notes) / 2.6


def shaped(x, a, r):
    n = len(x); t = np.arange(n) / SR; e = np.minimum(1, t / a) * np.minimum(1, (n / SR - t) / r); return x * (e[:, None] if x.ndim == 2 else e)


@functools.cache
def kick(): t = secs(.42); f = 47 + 120 * np.exp(-t * 34); return np.tanh(1.6 * np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 8.5)) + .12 * low(noise(len(t)), 3500) * np.exp(-t * 190)
@functools.cache
def clap(): t = secs(.3); e = sum(np.where(t > d, np.exp(-(t - d) * (170 if d < .02 else 19)), 0) for d in (0, .010, .021)); return band(noise(len(t)), 900, 5200) * e * .5
@functools.cache
def hat(open_=False): t = secs(.22 if open_ else .06); return high(noise(len(t)), 8200) * np.exp(-t * (17 if open_ else 75))


def bass(m, long): t = secs(long); x = np.sin(2 * np.pi * hz(m) * t) + .28 * low(saw(hz(m), len(t)), 420); return x * np.minimum(1, t / .006) * np.minimum(1, (long - t) / .05) * (.62 + .38 * np.exp(-t * 6))


def lead(line, seconds):
    """One voice that glides between its notes: (beat, note, beats)."""
    n = int(seconds * SR); f = np.zeros(n); a = np.zeros(n)
    for at, m, long in line: i, j = int(at * B * SR), int((at + long) * B * SR); f[i:] = hz(m); a[i:min(n, j)] = 1
    f[f == 0] = hz(line[0][1]); f = np.exp(low(np.log(f), 11, 1)) if len(f) else f; f[:2000] = hz(line[0][1]); t = np.arange(n) / SR; f = f * (1 + .0035 * np.sin(2 * np.pi * 5.1 * t)); a = low(a, 7, 1)
    return low(.5 * saw(f, n) + .6 * np.sin(2 * np.pi * np.cumsum(f) / SR) + .3 * saw(f * 1.004, n, .3), 2100) * a


def riser(seconds):
    n = int(seconds * SR); t = np.arange(n) / n; x = np.column_stack([noise(n), noise(n)]); return swept(x, 200 + 7500 * t ** 2.2) * (t ** 2)[:, None] * .35


def hush(seconds, f0, f1): n = int(seconds * SR); t = np.arange(n) / n; x = swept(np.column_stack([noise(n), noise(n)]), f0 * (f1 / f0) ** t); return high(x, 180) * (np.sin(np.pi * t) ** 1.6)[:, None]


def thud(size): t = secs(.3); f = (78 / size) * (1 + .9 * np.exp(-t * 60)); return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 17) + .35 * low(noise(len(t)), 900 / size) * np.exp(-t * 60)
def clack(size=1.0): t = secs(.09); return (band(noise(len(t)), 600 / size, 1900 / size) * np.exp(-t * 85) + .5 * np.sin(2 * np.pi * 210 / size * t) * np.exp(-t * 60))
def hum(m, seconds): x = chord((m, m + 7, m + 12), seconds); return shaped(low(x, 1500), .01, seconds * .8)


def room(x, seconds=1.9, dark=4200):
    n = int(seconds * SR); t = np.arange(n) / SR; r = low(np.column_stack([noise(n), noise(n)]), dark) * np.exp(-t * 3.4)[:, None]; r[:int(.018 * SR)] = 0; r /= np.sqrt((r ** 2).sum(0)); return np.column_stack([fftconvolve(x[:, k], r[:, k])[:len(x)] for k in (0, 1)])


def score():
    pads, drums, low_, tune, fx = (np.zeros((N, 2)) for _ in range(5)); beat = lambda k: k * B
    bars = [(12 + 4 * i, ROUND[i % 4]) for i in range(10)]
    # Files falling: one low chord that waits, and a pulse under it
    for k, (root, notes) in ((0, (45, (57, 60, 64))), (8, (41, (57, 60, 65)))): put(pads, beat(k), shaped(chord(notes, (8 if k == 0 else 4) * B + .1), .9 if k == 0 else .1, .1), .8)
    for k in range(12): put(low_, beat(k), bass(33 if k < 8 else 29, B * .42), .30 + .02 * k); put(low_, beat(k + .5), bass(33 if k < 8 else 29, B * .3), .16 + .012 * k)
    for at, (root, notes) in bars:
        put(pads, beat(at), shaped(chord(notes, 4 * B + .06), .02, .06), 1.0); quiet = 28 <= at < 36
        if at < 52 and not quiet:
            for off, long, m in ((0, .7, 0), (.75, .4, 0), (1.5, .8, 0), (2.5, .4, 12), (3, .45, 0), (3.5, .4, 7)): put(low_, beat(at + off), bass(root - 12, B * long) if m == 0 else bass(root - 12 + m, B * long), .5)
            for off in range(4): put(drums, beat(at + off), kick(), .62)
            for off in (1, 3): put(drums, beat(at + off), clap(), .42, .05)
            for q in range(16): put(drums, beat(at + q / 4) + (.012 if q % 2 else 0), hat(q % 4 == 2), (.085, .045, .13, .045)[q % 4], .25 * (-1) ** q)
        elif quiet: put(low_, beat(at), bass(root - 12, 3.8 * B), .42)
    for q in range(8): put(drums, beat(34 + q / 4), clap(), .05 + .028 * q)                 # back in from the episode
    root, notes = HOME; put(pads, beat(52), shaped(chord((48, *notes), T.LENGTH - T.END), .01, 3.6), 1.15); put(low_, beat(52), shaped(bass(36 - 12, T.LENGTH - T.END) + .5 * bass(36, T.LENGTH - T.END), .01, 3.5), .55); put(drums, beat(52), kick(), .7)
    # The tune: a soft synth voice, first over the name, again over the screens and home at the end
    a = [(0, 72, 1.4), (1.5, 74, .45), (2, 76, 1.8), (4, 74, 1.4), (5.5, 71, .45), (6, 67, 1.8), (8, 72, 1.4), (9.5, 71, .45), (10, 69, 1.4), (11.5, 67, .5), (12, 67, 3.6)]
    for at, line, much in ((12, a, .20), (28, [(0, 76, 3), (3, 79, 1), (4, 74, 3.6)], .11), (36, [*a[:9], (11, 72, .9), (12, 74, 1.4), (13.5, 76, .45), (14, 79, 1.8)], .20), (52, [(0, 76, 1.4), (1.5, 74, .45), (2, 72, 5)], .2)): put(tune, beat(at), lead(line, min(18 * B, T.LENGTH - beat(at))), much)
    # Its corner opens with the picture: shut while files fall, wide at the name, half shut inside the episode
    t = np.arange(N) / SR / B; cut = np.exp(np.interp(t, [0, 7, 11.7, 12, 20, 27, 28.5, 33, 35.9, 36, 52, 55, 62], np.log([260, 420, 2600, 6800, 4800, 5600, 1200, 1500, 4600, 6800, 6000, 4200, 700])))
    pads = swept(pads, cut)
    # Everything ducks under the kick
    duck = np.ones(N); hits = [12 + k for k in range(40) if not 28 <= 12 + k < 36]
    for k in hits: i = int(beat(k) * SR); n = min(N - i, int(.34 * SR)); duck[i:i + n] = np.minimum(duck[i:i + n], .36 + .64 * (np.arange(n) / n) ** 1.3)
    pads *= duck[:, None]; low_ *= (duck ** .8)[:, None]; tune *= (duck ** .4)[:, None]

    # What the things on screen sound like
    kept = pathlib.Path(__file__).resolve().parent.parent / "build/diorama/hits.json"        # film.py knows when each file really lands
    for i, (at, hard, x) in enumerate(json.loads(kept.read_text()) if kept.exists() else [(d + .85, 18, 0) for d in T.DROPS]):
        size = rng.uniform(.8, 1.25); much = min(1, hard / 18); pan = max(-.6, min(.6, x / 7)); put(fx, at, thud(size), (.52 if i == 0 else .3) * much, pan); put(fx, at + .004, clack(size), (.3 if i == 0 else .16) * much, pan); put(fx, at + .13 + .05 * rng.random(), clack(size * .9), .08 * much, pan)
    put(fx, T.SWEEP - .1, hush(2.0, 500, 6000), .16); put(fx, T.NAME - 3.2 * B, riser(3.2 * B), .5); put(fx, T.NAME, thud(1.7), .5); put(fx, T.NAME, hush(1.4, 7000, 500), .13)
    put(fx, T.DOCK, hush(1.0, 700, 3000), .12); put(fx, T.DOCK + .95, thud(1.0), .24)
    for i, d in enumerate(T.LANDS): put(fx, d - .02, clack(1.1 - .03 * i), .30, -.45 + .3 * (i % 4)); put(fx, d - .02, thud(.8), .13, -.45 + .3 * (i % 4))
    put(fx, T.PICK, clack(.55), .34, -.2); put(fx, T.DIVE, hush(T.EPISODE - T.DIVE + .5, 300, 5200), .22)
    for k in range(16): q = T.EPISODE + .25 + k * B / 2; put(fx, q, clack(1.9), .055 * (1 - .4 * (k % 2)), -.3); put(fx, q + .09, clack(2.1), .04, -.3)
    wash = hush(T.DEVICES - T.EPISODE, 900, 900); put(fx, T.EPISODE, wash, .035); put(fx, T.DEVICES - .2, hush(1.6, 5000, 400), .12)
    for i, d in enumerate(T.LIT): put(fx, d - .5, hush(.62, 700, 4200), .09, .3 * i); put(fx, d, hum((69, 72, 76)[i], .8), .13, (-.1, .2, .5)[i])
    put(fx, T.SEEN, clack(.6), .28); put(fx, T.SEEN, hum(72, .7), .12)
    for k, d in enumerate(T.TOLD): put(fx, d - .9, hush(.95, 600, 3600), .08, (-.5, .5)[k]); put(fx, d, hum((74, 79)[k], .9), .13, (-.5, .5)[k]); put(fx, d + .32, clack(.6), .2, (-.5, .5)[k])
    put(fx, T.END - 2 * B, riser(2 * B), .28); put(fx, T.END, thud(1.7), .5); put(fx, T.END, hush(1.8, 6000, 500), .12); put(fx, T.END + 1.55, clack(.8), .16)

    dry = high(pads, 110) * .62 + drums * .85 + low(low_, 900) * .62 + tune * .9 + fx; wet = room(high(pads, 250) * .25 + tune * .6 + fx * .32 + high(drums, 500) * .1)
    x = high(dry + wet * .55, 28); x = np.tanh(x * 1.15 / 1.0) ; end = np.minimum(1, (N - np.arange(N)) / (SR * 1.6)) ** 1.5; return x * end[:, None]


if __name__ == "__main__":
    x = score(); x *= .74 / np.abs(x).max()
    with wave.open(sys.argv[1], "wb") as w: w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((x * 32767).astype("<i2").tobytes())
