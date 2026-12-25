#!/usr/bin/env python3
"""The film: a folder of badly named files is the problem, and Anibeam is what sorts it out.

usage: film.py <out.mp4> [height fps]     all of it, silent; 540 30 is the draft, 1440 60 the real one
       film.py --still <dir> <t>...       single frames"""
import json, pathlib, subprocess, sys
from multiprocessing import Pool

import hand
from hand import *
from logos import anilist, myanimelist
from shows import episode, mug, opening, poster
import timeline as T

repo, build = HERE.parent.parent, HERE.parent / "build/story"
SAY = json.loads((HERE / "words.json").read_text())
PALE, DARK, SOFT, BLUE = 0xFFFFE06A, 0xFF35323F, 0xFF7B7168, 0xFFD8EBF2
SMOOTH = skia.SamplingOptions(skia.FilterMode.kLinear, skia.MipmapMode.kLinear)


@functools.cache
def icon(): return skia.Image.open(str(repo / "assets/logo/logo.png"))


def rim(c, pts, w, ink=INK): line(c, np.vstack([pts, pts[:1]]), w, ink)


# ---- the mess -----------------------------------------------------------------------------------

def folder(c, wide=0.0, on=1.0, filling=None):
    """A plain old folder. Whatever is in it is drawn between its back and its flap."""
    pen(c, quad([(-236, -300), (-226, -344), (-70, -344), (-44, -300), (236, -300), (236, 0), (-236, 0)], [10, 26, 26, 6, 26, 26, 26]), 0xFFD9A760, 9, on=on)
    if filling: filling()
    top, lean = -250 + 92 * wide, 34 * wide
    pen(c, quad([(-240 - lean, top), (240 + lean, top), (236, 0), (-236, 0)], [22, 22, 26, 26]), 0xFFF0C27B, 9, on=on)
    if on >= 1:
        with at(c, 0, top * .5, r=-3): pen(c, box(-88, -34, 176, 68, 8), WHITE, 6); text(c, SAY["label"], 0, 15, 46, INK, FILE)


def squash(t, hits, deep=.09):
    """A bounce after each hit, wider as it is flatter."""
    v = sum(math.exp(-(t - h) * 8) * math.cos((t - h) * 26) for h in hits if 0 <= t - h < .9)
    return dict(sx=1 + deep * v, sy=1 - deep * v)


def shade(c, x, y, w, alpha=.13): c.drawOval(skia.Rect.MakeXYWH(x - w, y - 11, w * 2, 26), colour(INK, alpha))


def paper(c, i):
    name = SAY["files"][i]; w = max(300, width(name, 30, FILE) + 96)
    tint = (SKY, PINK, WHITE, LEAF, CREAM, CORAL, WHITE, SKY)[i]
    pen(c, box(-w / 2, -36, w, 72, 13), WHITE, 6)
    pen(c, box(-w / 2 + 12, -24, 48, 48, 9), tint, 4.5, off=(1, 1)); flat(c, quad([(-w / 2 + 29, -11), (-w / 2 + 49, 0), (-w / 2 + 29, 11)], 2), INK)
    text(c, name, -w / 2 + 72, 10, 30, INK, FILE, align=0)


# Where each one ends up, thrown by hand: a rule makes a neat stack out of any numbers
REST = [(46, -214, 5), (-118, -246, -13), (50, -298, 56), (-64, -276, 8), (128, -300, -24), (372, -30, 7), (-96, -338, -37), (34, -374, 14)]
FELL = 5                 # this one slides off the pile and onto the floor
POKED = (7, 4, 1)


def placed(c, i, t):
    d = T.DROPS[i]
    if t < d - .75: return
    x, y, r = (196, -372, 21) if i == FELL else REST[i]
    side = -1 if i in (1, 3, 6) else 1; p = clamp((t - d + .75) / .75); up = 0
    if i == FELL: q = seg(t, d + .08, T.SLID, into); x, y, r = lerp(x, REST[i][0], q), lerp(y, REST[i][1], q * q), lerp(r, REST[i][2], q) + 40 * math.sin(q * math.pi)
    if i in POKED:
        k = T.POKES[POKED.index(i)]; up = seg(t, k - .12, k + .1, out) * (1 - seg(t, k + .4, k + .6))
    with at(c, lerp(side * 1000, x, p), lerp(-300, y, p) - 110 * math.sin(p * math.pi) - 74 * up, r=lerp(-side * 50, r, p) * (1 - .6 * up) + up * 3 * math.sin(t * 30)): paper(c, i)


def pile(c, t):
    """Files drop in; hunting through them only lifts one bad name after another."""
    for i in range(8):
        if i != FELL: placed(c, i, t)


def mess(c, t):
    c.clear(PAPER)
    y = 880; wide = seg(t, T.MESSY - .2, T.MESSY + .4)
    if t > .9: shade(c, 960, y + 4, 320, .13 * seg(t, .9, 1.4))
    with at(c, 960, y, 1.16, **squash(t, [1.3, *T.DROPS], .05)): folder(c, wide, seg(t, .2, 1.3), lambda: pile(c, t)); placed(c, FELL, t)
    for n, k in enumerate(T.POKES):
        q = clamp((t - k - .08) / .4)
        if q > 0 and t < T.MEET + .2:
            with at(c, (1370, 1520, 430)[n], (290, 450, 440)[n], spring(q) * (1 - seg(t, k + 1.1, k + 1.3)), (12, -14, 8)[n]): text(c, "?", 0, 40, 150, CORAL, TALK)
    if t > T.HUNT:
        x, y = lane(t, (T.HUNT, (1500, 1180)), (T.POKES[0] - .1, (1040, 470)), (T.POKES[0] + .3, (1040, 390)), (T.POKES[1] - .1, (1214, 505)), (T.POKES[1] + .3, (1214, 435)), (T.POKES[2] - .1, (700, 625)), (T.POKES[2] + .3, (700, 550)), (T.MEET - .4, (1180, 720)))
        cursor(c, x, y)
    say(c, t, .8, T.MESSY - .2, SAY["folder"]); say(c, t, T.MESSY + .1, T.HUNT - .1, SAY["messy"]); say(c, t, T.HUNT + .25, T.MEET - .3, SAY["hunt"])


def cursor(c, x, y, s=1.0):
    """A hand with one finger out."""
    with at(c, x, y, 1.25 * s, -8):
        pen(c, curve([(-4, 0), (2, -8), (10, 0), (12, 34), (30, 36), (48, 42), (58, 56), (54, 88), (42, 108), (8, 108), (-14, 82), (-28, 62), (-20, 54), (-4, 64)], True), WHITE, 6)


# ---- Anibeam ------------------------------------------------------------------------------------

def rays(c, t, x, y, r):
    """Its yellow, turning slowly, inside a hand-cut circle."""
    if r <= 0: return
    c.save(); c.clipPath(path_of(wander(dense(oval(x, y, r)), 0, 5), True), True); c.clear(YELLOW)
    for i in range(12):
        a = math.radians(i * 30 + t * 5); b = a + math.radians(15)
        flat(c, [(x, y), (x + math.cos(a) * 1700, y + math.sin(a) * 1700), (x + math.cos(b) * 1700, y + math.sin(b) * 1700)], PALE, 1, 0)
    c.restore()


def plate(c, size, sticker=0.0):
    """The icon, middle at the origin; `sticker` is the white edge around it."""
    if sticker: pen(c, box(-size * (.5 + sticker), -size * (.5 + sticker), size * (1 + 2 * sticker), size * (1 + 2 * sticker), size * (.24 + sticker)), WHITE, 9)
    with inside(c, box(-size / 2, -size / 2, size, size, size * .23)):
        c.drawColor(YELLOW); c.drawImageRect(icon(), skia.Rect.MakeWH(icon().width(), icon().height()), skia.Rect.MakeXYWH(-size / 2, -size / 2, size, size), SMOOTH)
    rim(c, box(-size / 2, -size / 2, size, size, size * .23), max(3, min(9, size * .035)))


def meet(c, t):
    a = T.MEET
    rays(c, t, 960, 420, 1500 * seg(t, a - .35, a + .15, into))
    p = clamp((t - a - .1) / .8)
    if p > 0:
        with at(c, 960, 372, spring(p), 14 * (1 - spring(p))): plate(c, 380, .07)
    leave = seg(t, T.LIBRARY - .25, T.LIBRARY, into); q = clamp((t - T.NAME) / .7)
    if q > 0:
        with at(c, 960, 800 - 40 * leave, .8 + .2 * spring(q)): text(c, "Anibeam", 0, 0, 220, INK, BRAND, min(1, q * 5) * (1 - leave))
    say(c, t, T.NAME + .5, T.LIBRARY - .25, SAY["meet"], 920, 74)


# The app, drawn 1422 by 800: a rail and a library

BIG = 1.2                # posters stand 240 by 360, and the second row runs off the bottom
def slot(i): return 150 + i % 4 * 316, 118 + i // 4 * 496


WATCHED = ((2, 12), (7, 13), (0, 12), (12, 12), (5, 11), (9, 12), (1, 10), (4, 13))


def app(c, t, landed=lambda i: 1.0, w=9, first=0):
    full = box(0, 0, 1422, 800, 30)
    with inside(c, full):
        flat(c, box(-10, -10, 1442, 820), 0xFFFFFCF2, amp=0); flat(c, box(-10, -10, 116, 820), NIGHT, amp=.5)
        with at(c, 53, 62): plate(c, 64)
        for k, y in enumerate((158, 238, 318, 398)):
            ink = YELLOW if k == 1 else 0xFFB9B3D6
            if k == 0: line(c, [(34, y), (53, y - 18), (72, y)], 6, ink); line(c, [(40, y - 2), (40, y + 18), (66, y + 18), (66, y - 2)], 6, ink)
            if k == 1: [rim(c, box(35 + 20 * a, y - 18 + 20 * b, 15, 15, 3), 5, ink) for a in (0, 1) for b in (0, 1)]
            if k == 2: rim(c, box(35, y - 16, 36, 34, 6), 6, ink); line(c, [(35, y - 5), (71, y - 5)], 6, ink)
            if k == 3: line(c, curve([(53, y + 18), (34, y - 2), (42, y - 16), (53, y - 6), (64, y - 16), (72, y - 2), (53, y + 18)]), 6, ink)
        text(c, SAY["library_title"], 150, 84, 58, INK, TALK, align=0)
        for n in range(8):
            i = (n + first) % 8; p = landed(i); x, y = slot(n)
            if p <= 0: pen(c, box(x, y, 240, 360, 18), None, 5, 0xFFD9D0BE); continue
            with at(c, x + 120, y + 180, BIG):
                with at(c, -100, -150): poster(c, i, t)
            q = clamp(p * 3 - .5); seen, all_ = WATCHED[i]; wide = 245 / all_
            text(c, SAY["shows"][i], x, y + 402, 31, INK, TALK, q, 0); text(c, f"{seen} of {all_}", x, y + 434, 25, SOFT, SMALL, q, 0)
            for k in range(all_):
                on = clamp(p * 3 - .5 - k * .1)
                if on > 0: flat(c, box(x + k * wide, y + 450, wide - 5, 15, 7), LEAF if k < seen else 0xFFDDD5C6, on, .6)
    rim(c, full, w)


WIN = (540, 196, .94)


def slot_on_screen(i): (x, y), (wx, wy, s) = slot(i), WIN; return wx + s * (x + 120), wy + s * (y + 180)


def library(c, t):
    """The icon opens into its window, and the files come to it."""
    c.clear(PAPER); a = T.OPEN; go = seg(t, a, a + .75); wx, wy, ws = WIN; ix, iy = wx + 53 * ws, wy + 62 * ws
    x, y = lerp(960, ix, go), lerp(372, iy, go) - 90 * math.sin(go * math.pi)
    rays(c, t, x, y, 1500 * (1 - seg(t, a, a + .8, out)))
    grown = seg(t, a + .5, a + 1.05, out)
    slide = seg(t, a + .5, a + 1.2, out); gone = [t > land - .7 for land in T.LANDS]
    if grown > 0:
        with at(c, ix, iy, ws * grown):
            with at(c, -53, -62): app(c, t, lambda i: clamp((t - T.LANDS[i]) / .5))
    if slide > 0:
        shade(c, lerp(-400, 250, slide), 936, 170)
        def left():
            for i in range(8):
                if not gone[i] and i != FELL:
                    fx, fy, r = REST[i]
                    with at(c, fx * .5, fy, r=r): paper(c, i)
        with at(c, lerp(-400, 250, slide), 932, .66): folder(c, 1 - seg(t, T.LANDS[-1], T.LANDS[-1] + .4), 1, left); left_over = REST[FELL]
        if not gone[FELL]:
            with at(c, lerp(-400, 250, slide) + left_over[0] * .33, 952, .66, left_over[2]): paper(c, FELL)
    for i, land in enumerate(T.LANDS):
        p = clamp((t - land + .7) / .7)
        if not 0 < p < 1: continue
        gx, gy = slot_on_screen(i); q = smooth(p); fx, fy = lerp(250 + (i == FELL) * 123, gx, q), lerp(952 if i == FELL else 730, gy, q) - math.sin(p * math.pi) * 130
        turn = clamp((fx - wx + 50) / 160)
        if turn < .5:
            with at(c, fx, fy, .72, lerp(REST[i][2], 0, q), sx=1 - turn * 1.9): paper(c, i)
        else:
            with inside(c, box(wx, wy, 1422 * ws, 800 * ws, 30 * ws)):
                with at(c, fx, fy, lerp(1.0, BIG * ws, q), sx=turn * 2 - 1):
                    with at(c, -100, -150): poster(c, i, t)
        if 0 < turn < 1:        # the moment Anibeam knows what it is
            for n in range(7):
                r = math.radians(n * 51 + i * 20); d = 60 + 90 * turn
                line(c, [(fx + math.cos(r) * d * 1.4, fy + math.sin(r) * d), (fx + math.cos(r) * (d + 34) * 1.4, fy + math.sin(r) * (d + 34))], 9 * (1 - turn) + 2, (YELLOW, CORAL)[n % 2])
    if grown < 1:
        with at(c, x, y, 1, -10 * math.sin(go * math.pi)): plate(c, lerp(380, 64 * ws, go), .07 * (1 - go))
    say(c, t, a + 1.0, T.PICK - .1, SAY["library"], 128, 84)


def picking(c, t):
    p, gone = seg(t, T.PICK - .85, T.PICK - .15), seg(t, T.PICK + .15, T.PICK + .4)
    if 0 < p and gone < 1:
        gx, gy = slot_on_screen(0); push = math.sin(clamp((t - T.PICK) / .2) * math.pi)
        with faded(c, 1 - gone): cursor(c, lerp(1200, gx + 20, p), lerp(1160, gy + 50, p) + 60 * gone, 1 - .12 * push)


# ---- watching -----------------------------------------------------------------------------------

SCREEN = (296, 196, 1328, 747)


def lit(c, t):
    """The episode, 1600 by 900: its intro, the jump past it, then the cat at work."""
    if t < T.SKIPPED: opening(c, t, SAY["shows"][0])
    else: episode(c, t, seg(t, T.SKIPPED + .5, T.SKIPPED + 1.1) * (1 - seg(t, T.REMEMBER - 1.3, T.REMEMBER - .8)) if t < T.REMEMBER else .5 - .5 * math.cos(t * 1.7))


def show_on(c, x, y, w, h, t, r=18, ink=9):
    with inside(c, box(x, y, w, h, r)):
        with at(c, x, y, max(w / 1600, h / 900)): lit(c, t)
    rim(c, box(x, y, w, h, r), ink)


def watching(c, t):
    p = seg(t, T.PICK + .1, T.PLAY + .45)
    c.drawRect(skia.Rect.MakeWH(W, H), colour(0xFF221F3B, seg(t, T.PICK + .1, T.PLAY + .1)))
    gx, gy = slot_on_screen(0); s = BIG * WIN[2]
    x, y, w, h = (lerp(a, b, p) for a, b in zip((gx - 100 * s, gy - 150 * s, 200 * s, 300 * s), SCREEN))
    glow = skia.Paint(Color=YELLOW, AntiAlias=True, MaskFilter=skia.MaskFilter.MakeBlur(skia.kNormal_BlurStyle, 60)); glow.setAlphaf(.22 * seg(t, T.PLAY + .1, T.PLAY + .7))
    c.drawRect(skia.Rect.MakeXYWH(x, y, w, h), glow)
    with inside(c, box(x, y, w, h, 20)):
        with at(c, x, y):
            with at(c, 0, 0, max(w / 1600, h / 900)): lit(c, t)
            if p < 1:
                with faded(c, 1 - seg(p, .3, .8)):
                    with at(c, 0, 0, max(w / 200, h / 300)): poster(c, 0, t)
        if p >= 1: controls(c, t)
    rim(c, box(x, y, w, h, 20), 10)
    say(c, t, T.PLAY + .3, T.SKIP - .2, SAY["play"], 134, 84, CREAM); say(c, t, T.SKIP + .2, T.SKIPPED + 1.4, SAY["skip"], 134, 84, CREAM)


def controls(c, t):
    x, y, w, h = SCREEN; a = seg(t, T.PLAY + .5, T.PLAY + .8) * (1 - seg(t, T.SKIPPED + 1.3, T.SKIPPED + 1.7)); by = y + h - 62
    if a > 0:
        line(c, [(x + 74, y + 40), (x + 48, y + 62), (x + 74, y + 84)], 9, WHITE, alpha=a); text(c, SAY["shows"][0], x + 104, y + 60, 38, WHITE, TALK, a, 0); text(c, SAY["episode"], x + 104, y + 96, 28, 0xFFD5D0EA, SMALL, a, 0)
        l, r = x + 60, x + w - 60; jump = seg(t, T.SKIPPED - .05, T.SKIPPED + .45)
        now = lerp(lerp(l + 30, l + 120, clamp((t - T.PLAY) / 3.6)), l + 380, jump)
        line(c, [(l, by), (r, by)], 12, WHITE, alpha=.35 * a); line(c, [(l + 30, by), (l + 380, by)], 12, CORAL, alpha=a)
        line(c, [(l, by), (now, by)], 12, YELLOW, alpha=a)
        hop = math.sin(jump * math.pi) * 130
        arc = seg(t, T.SKIPPED - .05, T.SKIPPED + .4)
        if arc > 0: line(c, curve([(l + 120, by - 24), (l + 180, by - 120), (l + 300, by - 130), (l + 376, by - 34)]), 9, YELLOW, on=arc, alpha=a * (1 - seg(t, T.SKIPPED + .8, T.SKIPPED + 1.1)))
        with at(c, now, by - hop): pen(c, oval(0, 0, 17), WHITE, 7, alpha=a)
        b = seg(t, T.SKIP - .1, T.SKIP + .25, spring) * (1 - seg(t, T.SKIPPED + .1, T.SKIPPED + .3))
        if b > 0:
            push = math.sin(clamp((t - T.SKIPPED + .1) / .2) * math.pi)
            with at(c, x + w - 190, by - 78, b * (1 - .1 * push)):
                pen(c, box(-150, -40, 300, 80, 24), YELLOW, 7)
                for k in (0, 1): flat(c, quad([(-118 + k * 22, -14), (-96 + k * 22, 0), (-118 + k * 22, 14)], 2), INK)
                text(c, SAY["button"], 34, 13, 38, INK, TALK)
            m = seg(t, T.SKIP + .3, T.SKIPPED - .15)
            if m > 0: cursor(c, lerp(x + w + 80, x + w - 150, m), lerp(y + h + 60, by - 70, m), .9 * (1 - .1 * push))
    line_ = seg(t, T.SKIPPED + 1.7, T.SKIPPED + 1.95) * (1 - seg(t, T.REMEMBER - .7, T.REMEMBER - .5))
    if line_ > 0:
        s = SAY["subtitle"]; ww = width(s, 46) + 60
        c.drawRRect(skia.RRect.MakeRectXY(skia.Rect.MakeXYWH(960 - ww / 2, by - 40, ww, 74), 18, 18), colour(0xFF14121F, .82 * line_)); text(c, s, 960, by + 13, 46, WHITE, TALK, line_)


# ---- lists --------------------------------------------------------------------------------------

def remember(c, t):
    c.clear(BLUE); a = T.REMEMBER; p = seg(t, a + .1, a + .75, out)
    with at(c, 960, lerp(1400, 360, p)):
        pen(c, box(-520, -100, 1040, 200, 34), WHITE, 9)
        show_on(c, -496, -76, 270, 152, a, 18, 6)
        text(c, SAY["shows"][0], -192, -14, 58, align=0); text(c, SAY["episode"], -192, 48, 42, SOFT, SMALL, align=0)
        done = seg(t, T.TICK, T.TICK + .2, spring)
        pen(c, oval(410, 0, 58), WHITE if done <= 0 else LEAF, 8)
        if done > 0: line(c, curve([(382, 2), (402, 24), (442, -24)], each=6), 14, WHITE, on=seg(t, T.TICK, T.TICK + .28))
    for k, side in enumerate((-1, 1)):
        q = seg(t, a + .45 + k * .15, a + 1.1 + k * .15, out); hit = T.LISTS[k]; arrow = seg(t, hit - .45, hit)
        line(c, curve([(960 + side * 120, 486), (960 + side * 130, 540), (960 + side * 330, 540), (960 + side * 350, 596)]), 9, on=arrow)
        if arrow >= 1: line(c, [(960 + side * 350 - 22, 574), (960 + side * 350, 598), (960 + side * 350 + 20, 572)], 9)
        with at(c, 960 + side * 430, lerp(1500, 780, q), **squash(t, [hit], .05)):
            pen(c, box(-390, -160, 780, 320, 34), WHITE, 9)
            with at(c, -340, -112, .74): (anilist, myanimelist)[k](c)
            text(c, SAY["lists"][k], -160, -14, 78, INK, TALK, align=0)
            f = seg(t, hit, hit + .35)
            for i in range(8):
                pen(c, box(-336 + i * 85, 72, 66, 52, 13), YELLOW if i < 2 else (LEAF if f > 0 and i == 2 else 0xFFEDE6DA), 6)
                if i == 2 and 0 < f < 1: pen(c, oval(-303 + i * 85, 98, 30 + 40 * f), None, 7 * (1 - f), LEAF)
    say(c, t, a + .35, T.FRIENDS - .3, SAY["remember"], 168, 84)


# ---- friends ------------------------------------------------------------------------------------

def person(c, k, t):
    """From behind, on their own sofa. 480 wide, the sofa's foot at y 0."""
    shake = math.sin(t * 34) * 5 * seg(t, T.RESUMED + .85, T.RESUMED + .95) * (1 - seg(t, T.RESUMED + 1.6, T.RESUMED + 1.95))
    shirt, hair = ((CORAL, 0xFF5A3A2E), (TEAL, 0xFFE8B04A), (PLUM, 0xFF2F2B33))[k]
    with at(c, 0, shake + 4 * math.sin(t * 1.8 + k)):
        pen(c, curve([(-104, 10), (-98, -96), (-50, -136), (50, -136), (98, -96), (104, 10)], True), shirt, 8)
        if k == 0: pen(c, oval(0, -302, 34), hair, 8)
        pen(c, curve([(-70, -196), (-56, -262), (0, -282), (56, -262), (70, -196), (46, -140), (-46, -140)], True), hair, 8)
        if k == 1:
            line(c, oval(0, -206, 80, 88, 190, 350), 13);
            for s in (-1, 1): pen(c, box(s * 78 - 15, -224, 30, 56, 13), CORAL, 7)
        if k == 2: pen(c, curve([(-74, -210), (-64, -276), (0, -298), (64, -276), (74, -210), (0, -226)], True), YELLOW, 8); pen(c, oval(0, -300, 11), YELLOW, 6)
    cloth = (SKY, PINK, LEAF)[k]
    pen(c, box(-236, -78, 472, 120, 34), cloth, 9)


def cable(c, pts, on=1.0, w=13, alpha=1.0):
    line(c, pts, w + 11, INK, on, alpha); line(c, pts, w, YELLOW, on, alpha)


def along(pts, q): p = dense(pts, False); return p[int(clamp(q) * (len(p) - 1))]


def spark(c, pts, q, r=19):
    if 0 < q < 1: x, y = along(pts, q); pen(c, oval(x, y, r), WHITE, 7, off=(0, 0))


def chain(c):
    """A join link: two links of a chain on a tag."""
    pen(c, box(-74, -44, 148, 88, 44), WHITE, 8)
    for x in (20, -20):
        with at(c, x, 0, r=-24): rim(c, box(-31, -15, 62, 30, 15), 17); rim(c, box(-31, -15, 62, 30, 15), 7, YELLOW)


def rooms(k, t):
    """Whether room k is paused at t, and the moment its episode has reached."""
    stop, go = T.PAUSED + k * T.RUN, T.RESUMED + (2 - k) * T.RUN
    return stop <= t < go, t if t < stop else T.PAUSED if t < go else t - (T.RESUMED - T.PAUSED)


def friends(c, t):
    a = T.FRIENDS; tints = (0xFFFBE3C0, 0xFFDDEBD3, 0xFFE4DDF0); c.clear(PAPER)
    for k in range(3):
        p = seg(t, a + .05 + k * .14, a + .65 + k * .14, out); paused, now = rooms(k, t)
        with at(c, 340 + k * 620, lerp(1500, 610, p)):
            room = box(-286, -350, 572, 760, 34)
            with inside(c, room):
                flat(c, box(-300, -360, 600, 800), tints[k]); flat(c, box(-300, 270, 600, 200), (0xFFE9BE8C, 0xFFB4CFA4, 0xFFBDB1D8)[k])
                show_on(c, -226, -296, 452, 254, now, 14, 8)
                dark = 0 if k == 0 else 1 - seg(t, T.JOINED[k], T.JOINED[k] + .25)
                if dark: flat(c, box(-222, -292, 444, 246, 12), 0xFF2A2740, dark)
                stop, go = T.PAUSED + k * T.RUN, T.RESUMED + (2 - k) * T.RUN
                if paused: flat(c, box(-222, -292, 444, 246, 12), 0xFF14121F, .45)
                shown = seg(t, stop, stop + .3, spring) * (1 - seg(t, go + .35, go + .6))
                if shown > 0:
                    with at(c, 0, -169, shown):
                        pen(c, oval(0, 0, 54), YELLOW, 8)
                        if paused: [flat(c, box(x, -23, 14, 46, 3), INK) for x in (-20, 6)]
                        else: flat(c, quad([(-14, -26), (28, 0), (-14, 26)], 3), INK)
                with at(c, 0, 400): person(c, k, t)
            rim(c, room, 9)
            for n in range(3):
                h = T.RESUMED + .85 + n * .16 + k * .05
                if h < t < h + 1.0: q = t - h; heart(c, (n - 1) * 96 + 12 * math.sin(q * 8), 60 - 170 * out(q), .9 * math.sin(min(1, q * 4) * math.pi / 2), CORAL, 1 - seg(q, .7, 1))
    # One line through all three
    wire = curve([(340, 592), (400, 660), (650, 706), (900, 660), (960, 592), (1020, 660), (1270, 706), (1520, 660), (1580, 592)])
    laid = clamp((t - T.JOINED[0] - .1) / (T.JOINED[2] - T.JOINED[0] - .1)); cable(c, wire, laid)
    for k in range(3):
        if laid >= k * .5 and laid > 0: pen(c, box(340 + k * 620 - 26, 566, 52, 38, 8), YELLOW, 7)
    # The link they join by pulls the line behind it
    held = seg(t, T.JOINED[0] - .3, T.JOINED[0] + .1, spring) * (1 - seg(t, T.JOINED[2] + .1, T.JOINED[2] + .35))
    if held > 0:
        with at(c, *along(wire, laid), held, 5 * math.sin(t * 9)): chain(c)
    spark(c, wire, (t - T.PAUSED) / (2 * T.RUN), 24); spark(c, wire, 1 - (t - T.RESUMED) / (2 * T.RUN), 24)
    for k, press in ((0, T.PAUSED), (2, T.RESUMED)):
        m, gone = seg(t, press - .75, press - .1), seg(t, press + .5, press + .8); x = 340 + k * 620
        if m > 0 and gone < 1:
            with faded(c, 1 - gone): cursor(c, lerp(x + 120, x + 14, m), lerp(1160, 456, m), 1 - .12 * math.sin(clamp((t - press + .05) / .2) * math.pi))
    say(c, t, a + .3, T.PAUSED - .3, SAY["friends"], 168, 84); say(c, t, T.PAUSED, T.LOCAL - .3, SAY["together"], 168, 84)


def heart(c, x, y, s, fill, alpha):
    with at(c, x, y, s): pen(c, curve([(0, -14), (16, -34), (38, -24), (34, 4), (0, 34), (-34, 4), (-38, -24), (-16, -34)], True), fill, 7, alpha=alpha)


# ---- one computer, or all of them ---------------------------------------------------------------

SHELF = 700


def device(c, k, x, w, t, on, first=0):
    """0 a laptop, 1 a computer with a screen, 2 a phone. It stands on the shelf with the app on it."""
    h = w * 9 / 16; m = (15, 18, 15)[k]; up = (30, 74, 16)[k] * (w / 480 if k < 2 else 1); y = SHELF - up - h - m
    if k == 0: pen(c, quad([(x - w / 2 - 20, SHELF - up), (x + w / 2 + 20, SHELF - up), (x + w / 2 + 62, SHELF - 2), (x - w / 2 - 62, SHELF - 2)], 9), 0xFFDDE1E7, 9)
    if k == 1: pen(c, quad([(x - 34, SHELF - up), (x + 34, SHELF - up), (x + 74, SHELF - 2), (x - 74, SHELF - 2)], 8), 0xFFC9CED6, 9); pen(c, box(x + w / 2 + 46, SHELF - 236, 112, 234, 12), 0xFF4A4340, 9); dot(c, x + w / 2 + 102, SHELF - 200, 9, LEAF); line(c, [(x + w / 2 + 72, SHELF - 60), (x + w / 2 + 132, SHELF - 60)], 7, 0xFF8B827C)
    if k == 2:
        with at(c, x + w / 2 + 6, SHELF, 1.1): mug(c)
    pen(c, box(x - w / 2 - m, y - m, w + 2 * m, h + 2 * m, (18, 18, 32)[k]), (0xFFC9CED6, 0xFF4A4340, 0xFF4A4340)[k], 9)
    glass = box(x - w / 2, y, w, h, (6, 6, 18)[k])
    with inside(c, glass):
        c.drawColor(DARK)
        if on > 0:
            with faded(c, on):
                with at(c, x - w / 2, y, w / 1422): app(c, t, w=0, first=first)
    rim(c, glass, 6)


def toggle(c, x, y, s, on):
    with at(c, x, y, s):
        pen(c, box(-92, -50, 184, 100, 50), YELLOW if on > .5 else 0xFFDCD3C2, 9); pen(c, oval(lerp(-42, 42, on), 0, 34), WHITE, 8, off=(0, 0))


PLACES = ((390, 470), (930, 500), (1580, 330))      # where the three stand once there are three


def sharing(c, t):
    c.clear(PAPER); a = T.LOCAL; part_ = seg(t, T.SHARE + .05, T.SHARE + .7)
    x0, w0 = lerp(960, PLACES[0][0], part_), lerp(690, PLACES[0][1], part_); low = SHELF + 4
    turns = [(T.SWITCHED + .15, T.PASSED, [[(390, low), (440, 880), (880, 880), (930, low)], [(390, low), (500, 1010), (1470, 1010), (1580, low)]]),
             (T.PASSED + .1, T.HOST, [[(930, low), (880, 880), (440, 880), (390, low)], [(930, low), (980, 900), (1530, 900), (1580, low)]]),
             (T.HOST + .1, 99, [[(960, 912), (890, 800), (440, 850), (390, low)], [(960, 912), (945, 820), (930, low)], [(960, 912), (1040, 800), (1530, 850), (1580, low)]])]
    for start, stop, wires in turns:
        out_, back = seg(t, start, start + .6), seg(t, stop - .35, stop - .1)
        if out_ <= 0 or back >= 1: continue
        for wire in reversed(wires):
            wire = curve(wire); cable(c, wire, out_ * (1 - back))
            if out_ >= 1 and back <= 0: [spark(c, wire, (t * .6 + n / 2) % 1, 15) for n in (0, 1)]
    line(c, [(60, SHELF), (1860, SHELF)], 9, on=seg(t, a, a + .5))
    # Each shows the library of whoever shares: the laptop's, then the second computer's
    arrive = seg(t, T.SWITCHED + .7, T.SWITCHED + 1.0); swap = T.PASSED + .75; dip = 1 - .75 * math.sin(clamp((t - swap + .2) / .4) * math.pi)
    for k, (x, w) in enumerate(PLACES):
        p = spring(clamp((t - (a + .15 if k == 0 else T.SHARE + .2 + k * .13)) / .7))
        if p <= .01: continue
        with at(c, x0 if k == 0 else x, SHELF, p):
            with at(c, 0, -SHELF): device(c, k, 0, w0 if k == 0 else w, t, (1.0 if k == 0 else arrive) * dip, 0 if t < swap else 4)
    s = seg(t, a + .9, a + 1.4, spring) * (1 - seg(t, T.SWITCHED + .25, T.SWITCHED + .5))
    if s > 0:
        with at(c, 960, 880, s): toggle(c, 230, -8, 1, seg(t, T.SWITCHED, T.SWITCHED + .15)); text(c, SAY["switch"], 100, 12, 56, INK, TALK, align=1)
        m = seg(t, T.SWITCHED - .7, T.SWITCHED - .1)
        if m > 0: cursor(c, lerp(1500, 1196, m), lerp(1180, 886, m), 1 - .12 * math.sin(clamp((t - T.SWITCHED + .05) / .2) * math.pi))
    # Whoever does the sharing wears the icon
    rise = seg(t, T.SERVER + .05, T.SERVER + .45, spring)
    if rise > 0:
        with at(c, 960, 1040, rise): pen(c, box(-150, -128, 300, 128, 20), 0xFF4A4340, 9); dot(c, 112, -34, 9, LEAF); line(c, [(40, -34), (84, -34)], 7, 0xFF8B827C)
    worn = seg(t, T.SWITCHED + .1, T.SWITCHED + .4, spring)
    if worn > 0:
        one, two = seg(t, T.PASSED - .3, T.PASSED + .1), seg(t, T.HOST - .3, T.HOST + .1)
        bx, by = lerp(lerp(390, 930, one), 890, two), lerp(SHELF + 34, 976, two) - 120 * math.sin(one * math.pi) - 90 * math.sin(two * math.pi)
        with at(c, bx, by, worn, 360 * (one + two)): plate(c, 88)
    for i, o, key in ((a + .35, T.SHARE - .2, "local"), (T.SHARE + .1, T.PASSED - .3, "share"), (T.PASSED, T.SERVER - .2, "swap"), (T.SERVER + .1, T.END - .3, "server")): say(c, t, i, o, SAY[key], 140, 84)


# ---- the name -----------------------------------------------------------------------------------

def ending(c, t):
    a = T.END; rays(c, t, 960, 340, 1500 * seg(t, a - .35, a + .15, into))
    p, q = clamp((t - a - .1) / .8), clamp((t - a - .6) / .7)
    if p > 0:
        with at(c, 960, 300, spring(p), -14 * (1 - spring(p))): plate(c, 300, .07)
    if q > 0:
        with at(c, 960, 662, .8 + .2 * spring(q)): text(c, "Anibeam", 0, 0, 190, INK, BRAND, min(1, q * 5))
    say(c, t, a + 1.3, 99, SAY["end"], 786, 80)
    b = seg(t, a + 2.2, a + 2.6)
    text(c, "anibeam.app", 960, 898, 54, INK, TALK, b); text(c, SAY["facts"], 960, 972, 36, 0xFF5B4A1C, SMALL, b)


# ---- a frame ------------------------------------------------------------------------------------

def wipe(c, t, at_, fill, x=960, y=1100):
    """A blot of the next scene's paper grows over this one."""
    p = seg(t, at_ - .4, at_, into)
    if 0 < p: flat(c, oval(x, y, 1500 * p), fill, 1, 6)


def draw(c, t):
    hand.boil = int(t * 6)
    if t < T.LIBRARY + .05:
        if t < T.MEET + .2: mess(c, t)
        if t > T.MEET - .35: meet(c, t)
    elif t < T.PLAY + .1:
        library(c, t)
        if t > T.PICK + .1: watching(c, t)
        picking(c, t)
    elif t < T.REMEMBER: watching(c, t); wipe(c, t, T.REMEMBER, BLUE)
    elif t < T.FRIENDS: remember(c, t); wipe(c, t, T.FRIENDS, PAPER)
    elif t < T.LOCAL: friends(c, t); wipe(c, t, T.LOCAL, PAPER)
    else:
        if t < T.END + .2: sharing(c, t)
        if t > T.END - .35: ending(c, t)


X264 = ["-crf", "17"]


def frame(t, height):
    s = skia.Surface(round(height * 16 / 9), height); c = s.getCanvas(); c.scale(height / H, height / H); draw(c, t)
    return s.makeImageSnapshot()


def part(job):
    n, a, b, height, fps, folder = job; out_ = pathlib.Path(folder) / f"{n:03d}.mp4"
    enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", f"{round(height * 16 / 9)}x{height}", "-r", str(fps), "-i", "-",
                            "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "medium", *X264, "-threads", "2",
                            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", str(out_)], stdin=subprocess.PIPE)
    for i in range(a, b): enc.stdin.write(frame(i / fps, height).toarray(colorType=skia.kRGBA_8888_ColorType).tobytes())
    enc.stdin.close()
    if enc.wait(): raise RuntimeError(f"part {n} did not encode")       # SystemExit would hang the pool
    return n


def still(job): folder, t, height = job; frame(t, height).save(f"{folder}/{t:06.2f}.png")


def main():
    if sys.argv[1] == "--still":
        pathlib.Path(sys.argv[2]).mkdir(parents=True, exist_ok=True)
        with Pool(5) as pool: pool.map(still, [(sys.argv[2], float(t), 720) for t in sys.argv[3:]], 1)
        return
    height, fps = (int(v) for v in sys.argv[2:4]) if len(sys.argv) > 3 else (1440, 60)
    folder = build / f"parts-{height}"; folder.mkdir(parents=True, exist_ok=True)
    jobs = [(n, n * fps, (n + 1) * fps, height, fps, str(folder)) for n in range(int(T.LENGTH))]
    with Pool(6) as pool:
        for n in pool.imap_unordered(part, jobs, 1): print(n, end=" ", flush=True)
    (folder / "parts.txt").write_text("".join(f"file '{n:03d}.mp4'\n" for n, *_ in jobs))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", str(folder / "parts.txt"), "-c", "copy", sys.argv[1]], check=True)


if __name__ == "__main__": main()
