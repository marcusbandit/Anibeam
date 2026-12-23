#!/usr/bin/env python3
"""The soundtrack: a dance tune on synths, drums and the noises of the things on screen, all synthesised.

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


# F, G, E minor, A minor: always on the way somewhere. The root, then the chord over it
ROUND = [(41, (57, 60, 64, 67)), (43, (59, 62, 65, 69)), (40, (55, 59, 62, 67)), (45, (57, 60, 64, 67))]
# The tune, a bar at a time: (beat, note, beats). The same rhythm every time, so it sticks
HOOK = [[(0, 76, .6), (.75, 76, .6), (1.5, 79, .4), (2, 81, .65), (2.75, 79, .6), (3.5, 76, .4)],
        [(0, 74, .6), (.75, 74, .6), (1.5, 76, .4), (2, 79, 1.6)],
        [(0, 71, .6), (.75, 74, .6), (1.5, 76, .4), (2, 79, .65), (2.75, 76, .6), (3.5, 74, .4)],
        [(0, 76, .6), (.75, 72, .6), (1.5, 74, .4), (2, 76, .9), (3, 74, .4), (3.5, 72, .4)]]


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


@functools.cache
def crash(): t = secs(1.9); x = high(rng.normal(size=(len(t), 2)), 4200); return x * (np.exp(-t * 2.6) * np.minimum(1, t / .002))[:, None] * .5
@functools.cache
def tom(m): t = secs(.32); return np.tanh(1.5 * np.sin(2 * np.pi * np.cumsum(hz(m) * (1 + .9 * np.exp(-t * 26))) / SR) * np.exp(-t * 11))


def bass(m, long):
    """Growls as it starts, then hums."""
    n = int(long * SR); t = np.arange(n) / SR; x = (.7 * saw(hz(m), n) + .5 * saw(hz(m) * 1.006, n, .4))[:, None]; x = np.tanh(1.7 * swept(x, 260 + 2300 * np.exp(-t * 15), .7)[:, 0])
    return (x * .62 + .75 * np.sin(2 * np.pi * hz(m) * t)) * np.minimum(1, t / .004) * np.minimum(1, (long - t) / .025)


def stab(notes, long, bright=1.0):
    """A handful of brass: the filter snaps shut behind it."""
    x = chord(notes, long + .10, .010); t = np.arange(len(x)) / SR; x = swept(x, 380 + 6800 * bright * np.exp(-t * 11), .8); return np.tanh(2.0 * x) * (np.minimum(1, t / .003) * np.minimum(1, np.maximum(0, long + .10 - t) / .09))[:, None]


def line_(notes, seconds, slide=26):
    """Pitch and loudness for one voice that slides into its notes."""
    n = int(seconds * SR); f = np.full(n, hz(notes[0][1])); a = np.zeros(n); fresh = np.zeros(n)
    for at, m, long in notes: i, j = int(at * B * SR), min(n, int((at + long) * B * SR)); f[i:] = hz(m); a[i:j] = 1; fresh[i:] = np.exp(-np.arange(n - i) / SR * 9)
    f = np.exp(low(np.log(f) - np.log(f[0]), slide, 1)) * f[0]; t = np.arange(n) / SR; late = 1 - np.clip(fresh * 4, 0, 1); f = f * (1 + .006 * late * np.sin(2 * np.pi * 5.6 * t)); return f, np.clip(low(a, 45, 1), 0, 1), fresh


def lead(notes, seconds):
    """The tune on a fat, bright synth: five saws and a square an octave down."""
    f, a, fresh = line_(notes, seconds); n = len(f); out = np.zeros((n, 2))
    for k, d in enumerate((-1, -.45, 0, .45, 1)): s = saw(f * (1 + .0065 * d), n, rng.random()); g = (d * .7 + 1) * np.pi / 4; out[:, 0] += s * np.cos(g); out[:, 1] += s * np.sin(g)
    sub = np.tanh(4 * np.sin(np.pi * np.cumsum(f) / SR)) * .5; out += sub[:, None]; return np.tanh(.75 * swept(out, 1700 + 4800 * fresh, .9)) * a[:, None]


def sings(notes, seconds, shift=0):
    """Something like a voice on the tune: a buzz through the shape of a mouth, a new vowel for every note."""
    f, a, fresh = line_(notes, seconds, 18); f = f * 2 ** (shift / 12); n = len(f); x = saw(f, n) + .6 * saw(f * 1.007, n, .5); out = np.zeros(n); mouths = (((820, 90, 1.0), (1250, 110, .7), (2900, 220, .35)), ((480, 70, 1.0), (1900, 140, .5), (2700, 220, .4)), ((430, 70, 1.0), (850, 90, .8), (2600, 220, .25)))
    for v, shape in enumerate(mouths):
        mine = np.zeros(n)
        for k, (at, m, long) in enumerate(notes):
            if k % 3 == v: mine[int(at * B * SR):int((at + long + .1) * B * SR)] = 1
        if not mine.any(): continue
        mine = low(mine, 30, 1); out += mine * sum(g * band(x, c - w, c + w) for c, w, g in shape)
    return out * a * 1.5


def riser(seconds):
    n = int(seconds * SR); t = np.arange(n) / n; x = np.column_stack([noise(n), noise(n)]); return swept(x, 200 + 7500 * t ** 2.2) * (t ** 2)[:, None] * .35


def hush(seconds, f0, f1): n = int(seconds * SR); t = np.arange(n) / n; x = swept(np.column_stack([noise(n), noise(n)]), f0 * (f1 / f0) ** t); return high(x, 180) * (np.sin(np.pi * t) ** 1.6)[:, None]


def thud(size): t = secs(.3); f = (78 / size) * (1 + .9 * np.exp(-t * 60)); return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 17) + .35 * low(noise(len(t)), 900 / size) * np.exp(-t * 60)
def clack(size=1.0): t = secs(.09); return (band(noise(len(t)), 600 / size, 1900 / size) * np.exp(-t * 85) + .5 * np.sin(2 * np.pi * 210 / size * t) * np.exp(-t * 60))
def hum(m, seconds): x = chord((m, m + 7, m + 12), seconds); return shaped(low(x, 1500), .01, seconds * .8)


def room(x, seconds=1.9, dark=4200):
    n = int(seconds * SR); t = np.arange(n) / SR; r = low(np.column_stack([noise(n), noise(n)]), dark) * np.exp(-t * 3.4)[:, None]; r[:int(.018 * SR)] = 0; r /= np.sqrt((r ** 2).sum(0)); return np.column_stack([fftconvolve(x[:, k], r[:, k])[:len(x)] for k in (0, 1)])


def score():
    pads, stabs, drums, low_, tune, fx = (np.zeros((N, 2)) for _ in range(6)); beat = lambda k: k * B
    # Which chord when: files fall (0), the name and the library (8), the episode (20), worlds, devices and lists (24), the name again (40), home (44)
    bars = [(0, 3), (4, 0), (8, 0), (12, 1), (16, 2), (20, 3), (24, 0), (28, 1), (32, 2), (36, 3), (40, 0)]
    for at, r in bars:
        root, notes = ROUND[r]; full = 8 <= at < 20 or at >= 24
        long = 2 if at == 4 else 4                      # the light gets a G under it, to lean on
        spans = [(at, long, root, notes)] + ([(6, 1.5, *ROUND[1])] if at == 4 else []) if at != 40 else [(40, 2, *ROUND[0]), (42, 2, *ROUND[1])]
        for a, n, root, notes in spans: put(pads, beat(a), shaped(chord(notes, n * B + .04), .02, .05), 1.0 if full or at == 20 else .75)
        for q in np.arange(.5, 4, 1) if full or at < 4 else ():
            a, n, root, notes = next(s for s in reversed(spans) if s[0] <= at + q); put(stabs, beat(at + q), stab([m + 12 for m in notes[:3]] + [notes[0]], .13, 1.0 if full else .22), .55 if full else .3)
        if full:
            for off, n, m in ((0, .42, 0), (.5, .2, 12), (.75, .36, 0), (1.5, .4, 0), (2, .2, 12), (2.5, .4, 0), (3, .2, 7), (3.25, .2, 12), (3.5, .42, 0)):
                a, _, root, notes = next(s for s in reversed(spans) if s[0] <= at + off); put(low_, beat(at + off), bass(root - 12 + m, B * n), .46)
            for q in range(16): put(drums, beat(at + q / 4) + (.010 if q % 2 else 0), hat(False), (.20, .11, .16, .13)[q % 4], .3 * (-1) ** q)
            for q in range(4): put(drums, beat(at + q + .5), hat(True), .36, -.1)
            for off in (1, 3): put(drums, beat(at + off), clap(), .75, .04); put(drums, beat(at + off), tom(55), .12)
        elif at < 8:
            for q in range(4 if at == 0 else 2): put(low_, beat(at + q), bass(root - 12, B * .32), .20 + .03 * (at + q)); put(low_, beat(at + q + .75), bass(root - 12, B * .18), .14 + .03 * (at + q)); put(drums, beat(at + q + .5), hat(False), .08 + .01 * at)
        elif at == 20:
            put(low_, beat(20), bass(root - 12, 2.9 * B), .34)
            for q in range(6): put(drums, beat(20 + q / 2), hat(False), .07, .2 * (-1) ** q)
    for k in T.KICKS: put(drums, k, kick(), .66)
    # Rolls that lead in, and a breath of nothing before each hit
    for start, many, step in ((6, 6, .25), (22.75, 5, .25), (38.75, 4, .25)):
        for q in range(many): put(drums, beat(start + q * step), clap(), .10 + .30 * q / many); put(drums, beat(start + q * step), tom(50 + 2 * q), .10 + .16 * q / many)
    for at, m in ((19, 57), (19.25, 55), (19.5, 52), (19.75, 48), (35.25, 55), (35.75, 50)): put(drums, beat(at), tom(m), .34, .4 - .06 * (60 - m))
    for at in (8, 24, 40): put(drums, beat(at), crash(), .42)
    # The tune: once over the name and the library, half hidden behind the episode, then all of it, louder, to the end
    def plays(at, bars_, synth, voice, high_=0.0):
        notes = [(k * 4 + b, m, n) for k, bar in enumerate(bars_) for b, m, n in bar]; long = min((len(bars_) * 4 + .2) * B, T.LENGTH - beat(at)); put(tune, beat(at), lead(notes, long), synth); put(tune, beat(at), sings(notes, long, -12), voice, -.15); put(tune, beat(at), sings(notes, long), voice * .55, .2)
        if high_: put(tune, beat(at), lead([(b, m + 12, n) for b, m, n in notes], long), high_)
    plays(8, HOOK[:3], .30, .34); plays(20, [HOOK[3][:4]], .07, .30); plays(24, HOOK, .32, .36, .07); plays(40, [[*HOOK[0][:3], (2, 79, .4), (2.5, 79, .4), (3, 81, .4), (3.5, 83, .45)]], .32, .36, .08)
    # Home: one big chord, and the last three notes on their own
    end = T.LENGTH - T.LAST; home = (48, 55, 60, 64, 71); put(pads, T.LAST, shaped(chord(home, end), .005, end * .8), 1.1); put(stabs, T.LAST, stab((60, 64, 67, 72), .5), .8); put(low_, T.LAST, shaped(bass(36, end), .003, end * .7), .55); put(drums, T.LAST, kick(), .8); put(drums, T.LAST, crash(), .42)
    put(tune, T.LAST, lead([(0, 84, 1.2), (1.5, 79, .4), (2, 84, 1.8)], end), .20); put(tune, T.LAST, sings([(0, 84, 1.2), (1.5, 79, .4), (2, 84, 1.8)], end, -12), .24)
    # The pads open with the picture: shut while files fall, wide at the name, half shut inside the episode
    t = np.arange(N) / SR / B; cut = np.exp(np.interp(t, [0, 5, 7.4, 8, 18, 20, 20.6, 22.5, 23.8, 24, 38, 40, 44, 50], np.log([300, 700, 3800, 6000, 5200, 5200, 900, 1100, 5000, 7000, 7000, 7500, 6500, 900])))
    pads = swept(pads, cut)
    # Everything ducks under the kick
    duck = np.ones(N)
    for k in T.KICKS: i = int(k * SR); n = min(N - i, int(.30 * SR)); duck[i:i + n] = np.minimum(duck[i:i + n], .22 + .78 * (np.arange(n) / n) ** 1.2)
    pads *= duck[:, None]; low_ *= duck[:, None]; stabs *= (duck ** .5)[:, None]; tune *= (duck ** .25)[:, None]
    for x in (pads, stabs, drums, low_, tune):          # the breath
        for at, n in ((7.62, .38), (23.8, .2), (39.72, .28)): i, j = int(beat(at) * SR), int(beat(at + n) * SR); x[i:j] *= np.linspace(1, 0, j - i)[:, None] ** 6

    # What the things on screen sound like
    kept = pathlib.Path(__file__).resolve().parent.parent / "build/diorama/hits.json"        # film.py knows when each file really lands
    for i, (at, hard, x) in enumerate(json.loads(kept.read_text()) if kept.exists() else [(d + .7, 20, 0) for d in T.DROPS]):
        size = rng.uniform(.8, 1.25); much = min(1, hard / 20); pan = max(-.6, min(.6, x / 7)); put(fx, at, thud(size), (.8 if i == 0 else .42) * much, pan); put(fx, at + .004, clack(size), (.4 if i == 0 else .22) * much, pan)
    for k, a in enumerate(T.SLASHES): put(fx, a - .10, hush(.42, 900, 7500), .34, (-1) ** k * .4); put(fx, a, hum((69, 72, 76)[k], .5), .16)
    put(fx, T.SWEEP, riser(T.NAME - T.SWEEP - .16), .75)
    for a in (T.NAME, T.END): put(fx, a, thud(2.2), .9); put(fx, a, hush(1.2, 8000, 400), .26)
    for k in range(7):
        for a in (T.SPELL, T.at(41)): put(fx, a + .03 * k + .1, clack(.8 - .04 * k), .20, -.4 + .13 * k)
    put(fx, T.DOCK - .05, hush(.6, 600, 4200), .24); put(fx, T.DOCK + .45, thud(1.0), .4)
    for i, d in enumerate(T.LANDS): put(fx, d - .32, hush(.34, 1200, 7000), .12, -.45 + .3 * (i % 4)); put(fx, d - .01, clack(1.1 - .05 * i), .42, -.45 + .3 * (i % 4)); put(fx, d - .01, thud(.8), .24, -.45 + .3 * (i % 4))
    put(fx, T.RIPPLE - .05, hush(.5, 800, 3500), .14); put(fx, T.PICK, clack(.5), .55, -.2); put(fx, T.DIVE, hush(T.EPISODE - T.DIVE + .2, 300, 6500), .42)
    for k in range(12): q = T.EPISODE + .12 + k * B / 3; put(fx, q, clack(1.9), .10 * (1 - .4 * (k % 2)), -.3); put(fx, q + .06, clack(2.1), .06, -.3)
    put(fx, T.FLASH[0] - 1.6 * B, riser(1.4 * B), .55)
    for k, a in enumerate(T.FLASH): put(fx, a - .02, hush(.34, (400, 1500, 500, 2500)[k], (6000, 700, 3000, 9000)[k]), .24, (-1) ** k * .3); put(fx, a + (.07 if k == 3 else 0), thud(1.5), .4)
    ding = secs(.7); put(fx, T.FLASH[3] + .07, sum(np.sin(2 * np.pi * f * ding) * np.exp(-ding * (6 + k)) for k, f in enumerate((2093, 3322, 4710))) * .3, .12, .2)
    put(fx, T.DEVICES, hush(.8, 6000, 500), .24)
    for i, d in enumerate(T.LIT): put(fx, d - .28, hush(.32, 700, 5200), .16, .3 * i); put(fx, d, clack(.7), .3, (-.1, .2, .5)[i]); put(fx, d + .26, thud(1.2 - .25 * i), .34, (-.1, .2, .5)[i])
    for i, a in enumerate((32, 32.25, 32.5, 33)): put(fx, T.at(a) + .26, thud((1.3, .95, .75, 1.1)[i]), .3, (0, .3, .5, -.5)[i])
    put(fx, T.LISTS - .24, hush(.48, 700, 6500), .42)
    for k in range(2): put(fx, T.at(34.5 + .25 * k) + .1, thud(.9), .3, (-.5, .5)[k])
    put(fx, T.SEEN, clack(.6), .45); put(fx, T.SEEN, hum(76, .5), .16)
    for k, d in enumerate(T.TOLD): put(fx, d - .34, hush(.36, 600, 4600), .15, (-.5, .5)[k]); put(fx, d, hum((79, 84)[k], .6), .16, (-.5, .5)[k]); put(fx, d + .12, clack(.6), .36, (-.5, .5)[k])
    put(fx, T.GATHER, riser(T.END - T.GATHER - .12), .8); put(fx, T.LINE - .06, hush(.4, 900, 4500), .14); put(fx, T.SITE, clack(.7), .42); put(fx, T.SITE, thud(.9), .3)

    dry = high(pads, 130) * .46 + high(stabs, 160) * .50 + drums * .95 + low(low_, 2600) * .66 + high(tune, 180) * .95 + fx * .8; wet = room(high(pads, 250) * .2 + stabs * .22 + tune * .5 + fx * .22 + high(drums, 500) * .10, 1.5, 5200)
    x = high(dry + wet * .42, 30); x = low(x + .9 * high(x, 3200, 1), 15500); x = low(np.tanh(x * 1.05), 17500); fade = np.minimum(1, (N - np.arange(N)) / (SR * .9)) ** 1.3; return x * fade[:, None]


if __name__ == "__main__":
    x = score(); x *= .74 / np.abs(x).max()
    with wave.open(sys.argv[1], "wb") as w: w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((x * 32767).astype("<i2").tobytes())
