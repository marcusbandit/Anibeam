#!/usr/bin/env python3
"""The film: a folder wakes up, eats its files, and turns out to be Anibeam.

usage: film.py <out.mp4> [height fps]     all of it, silent; 540 30 is the draft, 1080 60 the real one
       film.py --still <dir> <t>...       single frames"""
import json, pathlib, subprocess, sys
from multiprocessing import Pool

import hand
from hand import *
from shows import episode, mug, opening, poster
import timeline as T

repo, build = HERE.parent.parent, HERE.parent / "build/story"
SAY = json.loads((HERE / "words.json").read_text())
FLOOR = 800         # where the folder stands


def picture(path): return skia.Image.open(str(path))


@functools.cache
def mal(): return picture(build / "logos/mal-logo-xsmall@2x.png")


@functools.cache
def icon(): return picture(repo / "assets/logo/logo.png")


ANI = ("M24 17.53v2.421c0 .71-.391 1.101-1.1 1.101h-5l-.057-.165L11.84 3.736c.106-.502.46-.788 1.053-.788h2.422c.71 0 1.1.391 1.1 1.1v12.38H22.9c.71 0 1.1.392 1.1 1.101z",
       "M11.034 2.947l6.337 18.104h-4.918l-1.052-3.131H6.019l-1.077 3.131H0L6.361 2.948h4.673zm-.66 10.96-1.69-5.014-1.541 5.015h3.23z")


# ---- the folder ---------------------------------------------------------------------------------

def back(c, on=1.0, alpha=1.0):
    """What stands behind the files."""
    pen(c, quad([(-236, -300), (-226, -344), (-70, -344), (-44, -300), (236, -300), (236, 0), (-236, 0)], [10, 26, 26, 6, 26, 26, 26]), GOLD, 9, on=on, alpha=alpha)


def front(c, wide=0.0, look=(0, 0), blink=1.0, mouth=0.0, on=1.0, smile=1.0):
    """The flap with the face on it. `wide` is how far it leans open."""
    top, lean = -250 + 92 * wide, 34 * wide
    pen(c, quad([(-240 - lean, top), (240 + lean, top), (236, 0), (-236, 0)], [22, 22, 26, 26]), YELLOW, 9, on=on)
    if on < 1: return
    y = top * .56
    for s in (-1, 1):
        x = s * 58 + look[0] * 16
        if blink > .2: pen(c, oval(x, y + look[1] * 12, 13, 19 * blink), INK, 0, None, off=(0, 0))
        else: line(c, curve([(x - 15, y + 2), (x, y + 8), (x + 15, y + 2)]), 8)
        flat(c, oval(s * 116 + look[0] * 8, y + 34, 24, 14), 0xFFF9A03F, .65)
    mx, my = look[0] * 16, y + 34 + look[1] * 8
    if mouth > .05: pen(c, oval(mx, my + 6, 17 + 8 * mouth, 4 + 24 * mouth), INK, 0, None, off=(0, 0))
    elif smile: line(c, curve([(mx - 20, my), (mx, my + 13), (mx + 20, my)]), 8)


def blinking(t): return .1 if any(0 < t - b < .13 for b in (1.7, 2.0, 5.2, 8.6, 10.2, 13.1, 14.9, 19.3, 21.7, 25.6, 29.7, 34.0, 36.1, 38.1)) else 1.0


def squash(t, hits, deep=.09):
    """A bounce after each hit, wider as it is flatter."""
    v = sum(math.exp(-(t - h) * 8) * math.cos((t - h) * 26) for h in hits if 0 <= t - h < .9)
    return dict(sx=1 + deep * v, sy=1 - deep * v)


def shade(c, x, y, w, alpha=.13): c.drawOval(skia.Rect.MakeXYWH(x - w, y - 11, w * 2, 26), colour(INK, alpha))


# ---- files --------------------------------------------------------------------------------------

def paper(c, i, on=1.0):
    name = SAY["files"][i]; w = max(300, width(name, 30, FILE) + 96)
    tint = (SKY, PINK, WHITE, LEAF, CREAM, CORAL, WHITE, SKY)[i]
    pen(c, box(-w / 2, -36, w, 72, 13), WHITE, 6)
    pen(c, box(-w / 2 + 12, -24, 48, 48, 9), tint, 4.5, off=(1, 1)); flat(c, quad([(-w / 2 + 29, -11), (-w / 2 + 49, 0), (-w / 2 + 29, 11)], 2), INK)
    text(c, name, -w / 2 + 72, 10, 30, INK, FILE, align=0)


def falling(c, t):
    """Files drop in from above; the ones that have landed stick out of the folder."""
    for i, d in enumerate(T.DROPS):
        side = -1 if i % 2 else 1
        rest = (side * (30 + (i * 53) % 120), -226 - (i // 2) * 40 - 14 * (i % 2), side * (6 + (i * 7) % 17))
        if t < d - .75: continue
        p = clamp((t - d + .75) / .75)
        x, y, r = rest
        with at(c, lerp(side * (330 + 40 * (i % 3)), x, out(p)), lerp(-1000, y, p * p) + 7 * squash(t, T.DROPS[i:i + 1], 1)["sx"] - 7, r=lerp(-side * 50, r, p)): paper(c, i)


# ---- scenes on paper ----------------------------------------------------------------------------

def ground(c, colour_=PAPER): c.clear(colour_)


def grid(i): return 960 + (i % 4 - 1.5) * 262, 338 + i // 4 * 322


def opening_scene(c, t):
    """The folder is drawn, fills up, swallows, meets the icon and beams its shows out."""
    ground(c)
    drawn = seg(t, .25, 1.35); gulp = seg(t, T.GULP - .25, T.GULP, into)
    small = seg(t, T.LIBRARY - .15, T.LIBRARY + .7)
    x, y, s = 960, lerp(FLOOR + 60, 1125, small), lerp(1.12, .62, small)
    wide = lane(t, (T.MESSY - .2, 0), (T.MESSY + .4, 1), (T.GULP - .1, 1), (T.GULP + .15, 0), (T.LIBRARY - .1, 0), (T.LIBRARY + .3, 1), (T.PICK - .4, 1), (T.PICK, 0))
    looks = lane(t, (1.4, (0, 0)), (1.9, (-1, 0)), (2.4, (-1, 0)), (2.7, (0, -1)), (T.MESSY + .4, (0, -1.2)), (T.GULP - .4, (0, -1.2)), (T.GULP, (0, 0)),
                 (T.MEET + .4, (0, 0)), (T.MEET + .7, (1.2, 0)), (T.LIBRARY - .4, (1.2, 0)), (T.LIBRARY, (0, -1.2)))
    hop = max(0, math.sin(clamp((t - T.GULP) / .42) * math.pi)) * 54
    if t > .9: shade(c, x, y + 4, 290 * s, .13 * seg(t, .9, 1.4))
    if small > 0: beam_up(c, t)
    stand = squash(t, [1.35, *T.DROPS, T.GULP + .42, T.LIBRARY + .1], .055)
    with at(c, x, y - hop, s, **stand):
        back(c, drawn)
        if t < T.GULP:      # swallowed: nothing may show below the mouth
            c.save(); c.clipRect(skia.Rect.MakeLTRB(-2000, -3000, 2000, lerp(-20, -150, gulp)))
            with at(c, 0, gulp * 330, sx=1 - .45 * gulp): falling(c, t)
            c.restore()
    if t > T.LIBRARY: shelf(c, t)       # out of the folder: behind its flap, in front of its back
    with at(c, x, y - hop, s, **stand):
        front(c, wide, looks, blinking(t), clamp(wide - .3) * (t < T.LIBRARY) + .6 * math.sin(clamp((t - T.GULP - .4) / .5) * math.pi), seg(t, .55, 1.5))
    if t < T.LIBRARY + .6: visitor(c, t)
    say(c, t, .9, T.MESSY - .25, SAY["folder"]); say(c, t, T.MESSY + .1, T.GULP - .35, SAY["messy"])
    say(c, t, T.MEET + .25, T.LIBRARY - .35, SAY["meet"]); say(c, t, T.LIBRARY + .3, T.PLAY - .7, SAY["library"], 122, 80)


def visitor(c, t):
    """The app's icon hops in from the right and settles beside the folder."""
    a = T.MEET + .2
    if t < a: return
    p = clamp((t - a) / 1.35); go = seg(t, T.LIBRARY - .3, T.LIBRARY + .05, into)
    x = lerp(2080, 1420, 1 - (1 - p) ** 1.6); hop = abs(math.sin(p * math.pi * 3)) * 130 * (1 - p * .6)
    x, y, s = lerp(x, 960, go), FLOOR + 60 - hop - math.sin(go * math.pi) * 330 - go * 220, lerp(1, .3, go)
    if go < 1:
        shade(c, x, FLOOR + 64, 100 * (1 - go), .13 * max(0, 1 - go * 4))
        with at(c, x, y, s, r=(1 - p) * 40 + go * 60, **squash(t, [a + 1.35 * k / 3 for k in (1, 2, 3)], .08)): badge(c, 200)


def badge(c, size):
    with at(c, -size / 2, -size, size / 200):
        pen(c, box(0, 0, 200, 200, 48), YELLOW, 8 * 200 / size * .9)
        c.drawImageRect(icon(), skia.Rect.MakeWH(icon().width(), icon().height()), skia.Rect.MakeXYWH(3, 3, 194, 194), skia.SamplingOptions(skia.FilterMode.kLinear, skia.MipmapMode.kLinear))
        line(c, np.vstack([(b := box(0, 0, 200, 200, 46)), b[:1]]), 8 * 200 / size * .9)


def beam_up(c, t):
    p = seg(t, T.LIBRARY + .1, T.LIBRARY + .5) * (1 - seg(t, T.LANDS[-1] + .1, T.LANDS[-1] + .6))
    if p <= 0: return
    wide = lerp(140, 820, p) + 12 * math.sin(t * 9)
    flat(c, [(960 - 140, 990), (960 + 140, 990), (960 + wide, -80), (960 - wide, -80)], YELLOW, .34 * p, 1)


def shelf(c, t):
    """Files ride the beam up and turn into posters on the way."""
    for i, land in enumerate(T.LANDS):
        go = land - .8
        if t < go: continue
        p = clamp((t - go) / .8); q = out(p); gx, gy = grid(i)
        x, y = lerp(960, gx, q), lerp(960, gy, q) - math.sin(p * math.pi) * 70
        s = lerp(.3, .96, q) * (1 + .07 * math.exp(-(t - land) * 7) * math.sin((t - land) * 24) if t > land else 1)
        turn = seg(p, .25, .6); tilt = (1 - q) * (i % 4 - 1.5) * 22
        picked = i == 0 and t > T.PICK - .3
        if picked: s *= 1 + .06 * seg(t, T.PICK - .3, T.PICK - .1) - .1 * math.sin(clamp((t - T.PICK) / .2) * math.pi)
        if turn < .5:
            with at(c, x, y, s * 1.4, tilt, sx=1 - turn * 1.9): paper(c, i)
        else:
            with at(c, x, y, s, tilt, sx=turn * 2 - 1):
                with at(c, -100, -150): poster(c, i, t)


def picking(c, t):
    p, gone = seg(t, T.PICK - 1.2, T.PICK - .35), seg(t, T.PICK + .15, T.PICK + .4)
    if 0 < p and gone < 1:
        gx, gy = grid(0); push = math.sin(clamp((t - T.PICK) / .2) * math.pi)
        with faded(c, 1 - gone): cursor(c, lerp(960, gx + 26, p), lerp(900, gy + 60, p) + 60 * gone, 1 - .12 * push)


def cursor(c, x, y, s=1.0):
    """A hand with one finger out."""
    with at(c, x, y, 1.25 * s, -8):
        pen(c, curve([(-4, 0), (2, -8), (10, 0), (12, 34), (30, 36), (48, 42), (58, 56), (54, 88), (42, 108), (8, 108), (-14, 82), (-28, 62), (-20, 54), (-4, 64)], True), WHITE, 6)


# ---- the dark room ------------------------------------------------------------------------------

SCREEN = (416, 186, 1088, 612)


def lit(c, t, alpha=1.0):
    """The film itself, 1600 by 900: its intro, the jump past it, then the cat at work."""
    if t < T.SKIPPED: opening(c, t, SAY["shows"][0])
    else: episode(c, t, seg(t, T.SKIPPED + .5, T.SKIPPED + 1.1) * (1 - seg(t, T.REMEMBER - 1.3, T.REMEMBER - .8)) if t < T.REMEMBER else .5 - .5 * math.cos(t * 1.7))


def show_on(c, x, y, w, h, t, r=18, ink=9):
    with inside(c, box(x, y, w, h, r)):
        with at(c, x, y, max(w / 1600, h / 900)): lit(c, t)
    line(c, np.vstack([(b := box(x, y, w, h, r)), b[:1]]), ink)


def dark_room(c, t):
    p = seg(t, T.PICK + .1, T.PLAY + .45)
    c.drawRect(skia.Rect.MakeWH(W, H), colour(0xFF221F3B, seg(t, T.PICK + .1, T.PLAY + .1)))
    gx, gy = grid(0)
    x, y, w, h = (lerp(a, b, p) for a, b in zip((gx - 98, gy - 147, 196, 294), SCREEN))
    fold = seg(t, T.PLAY + .1, T.PLAY + .7, out)
    light = fold * (.42 + .02 * math.sin(t * 7))
    flat(c, [(880, 910), (1040, 910), (x + w - 4, y + h), (x + 4, y + h)], YELLOW, light, 2)
    glow = skia.Paint(Color=YELLOW, AntiAlias=True, MaskFilter=skia.MaskFilter.MakeBlur(skia.kNormal_BlurStyle, 60)); glow.setAlphaf(.22 * fold)
    c.drawRect(skia.Rect.MakeXYWH(x, y, w, h), glow)
    with inside(c, box(x, y, w, h, 20)):
        with at(c, x, y):
            with at(c, 0, 0, max(w / 1600, h / 900)): lit(c, t)
            if p < 1:
                with faded(c, 1 - seg(p, .3, .8)):
                    with at(c, 0, 0, max(w / 200, h / 300)): poster(c, 0, t)
        if p >= 1: controls(c, t)
    line(c, np.vstack([(b := box(x, y, w, h, 20)), b[:1]]), 10)
    with at(c, 960, lerp(1320, 1052, fold), .5): back(c); front(c, .55, (0, -1.1), blinking(t))
    say(c, t, T.PLAY + .3, T.SKIP - .2, SAY["play"], 124, 80, CREAM); say(c, t, T.SKIP + .25, T.SKIPPED + 1.2, SAY["skip"], 124, 80, CREAM)


def controls(c, t):
    x, y, w, h = SCREEN; a = seg(t, T.PLAY + .5, T.PLAY + .8) * (1 - seg(t, T.SKIPPED + 1.3, T.SKIPPED + 1.7)); by = y + h - 62
    if a > 0:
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
    ground(c, 0xFFD8EBF2)
    a = T.REMEMBER
    p = seg(t, a + .1, a + .75, out)
    with at(c, 960, lerp(1400, 360, p)):
        pen(c, box(-520, -100, 1040, 200, 34), WHITE, 9)
        with inside(c, box(-496, -76, 270, 152, 18)):
            with at(c, -496, -76, .17): episode(c, t, 1)
        line(c, np.vstack([(b := box(-496, -76, 270, 152, 18)), b[:1]]), 6)
        text(c, SAY["shows"][0], -192, -14, 58, align=0); text(c, SAY["episode"], -192, 48, 42, 0xFF7B7168, SMALL, align=0)
        done = seg(t, T.TICK, T.TICK + .2, spring)
        pen(c, oval(410, 0, 58), WHITE if done <= 0 else LEAF, 8)
        if done > 0: line(c, curve([(382, 2), (402, 24), (442, -24)], each=6), 14, WHITE, on=seg(t, T.TICK, T.TICK + .28))
    for k, side in enumerate((-1, 1)):
        q = seg(t, a + .45 + k * .15, a + 1.1 + k * .15, out); hit = T.LISTS[k]
        arrow = seg(t, hit - .45, hit)
        line(c, curve([(960 + side * 120, 486), (960 + side * 130, 540), (960 + side * 330, 540), (960 + side * 350, 606)]), 9, on=arrow)
        if arrow >= 1: line(c, [(960 + side * 350 - 22, 584), (960 + side * 350, 608), (960 + side * 350 + 20, 582)], 9)
        with at(c, 960 + side * 430, lerp(1500, 780, q), **squash(t, [hit], .05)):
            pen(c, box(-390, -150, 780, 300, 34), WHITE, 9)
            if k == 0:
                w = width("AniList", 104, ANILIST) + 124
                with at(c, -w / 2, -106, 104 / 24):
                    for d, ink in zip(ANI, (0xFF02A9FF, 0xFF152232)): c.drawPath(svg(d), colour(ink))
                text(c, "AniList", -w / 2 + 124, -20, 104, 0xFF152232, ANILIST, align=0)
            else:
                m = mal(); w = 640
                c.drawImageRect(m, skia.Rect.MakeWH(m.width(), m.height()), skia.Rect.MakeXYWH(-w / 2, -112, w, w * m.height() / m.width()), skia.SamplingOptions(skia.CubicResampler.Mitchell()))
            f = seg(t, hit, hit + .35)
            for i in range(8):
                pen(c, box(-332 + i * 84, 52, 66, 52, 13), YELLOW if i < 3 else (LEAF if f > 0 and i == 3 else 0xFFEDE6DA), 6)
                if i == 3 and 0 < f < 1: pen(c, oval(-299 + i * 84, 78, 30 + 40 * f), None, 7 * (1 - f), LEAF)
    say(c, t, a + .35, T.FRIENDS - .3, SAY["remember"], 168, 84)


@functools.cache
def svg(d): return skia_path(d)


def skia_path(d):
    """Enough of SVG's path language for the two halves of AniList's mark."""
    import re
    tok = re.findall(r"[a-zA-Z]|-?\d*\.\d+|-?\d+", d); p = skia.Path(); i = 0; x = y = sx = sy = 0.0; cmd = "M"; p.setFillType(skia.PathFillType.kEvenOdd)
    num = lambda n: [float(v) for v in tok[i:i + n]]
    while i < len(tok):
        if tok[i].isalpha(): cmd = tok[i]; i += 1
        if cmd in "zZ": p.close(); x, y = sx, sy; continue
        rel = cmd.islower(); k = cmd.upper(); ox, oy = (x, y) if rel else (0, 0)
        if k == "M": a = num(2); i += 2; x, y = ox + a[0], oy + a[1]; sx, sy = x, y; p.moveTo(x, y); cmd = "l" if rel else "L"
        elif k == "L": a = num(2); i += 2; x, y = ox + a[0], oy + a[1]; p.lineTo(x, y)
        elif k == "H": a = num(1); i += 1; x = ox + a[0]; p.lineTo(x, y)
        elif k == "V": a = num(1); i += 1; y = oy + a[0]; p.lineTo(x, y)
        elif k == "C": a = num(6); i += 6; p.cubicTo(ox + a[0], oy + a[1], ox + a[2], oy + a[3], ox + a[4], oy + a[5]); x, y = ox + a[4], oy + a[5]
        else: raise ValueError(cmd)
    return p


# ---- friends ------------------------------------------------------------------------------------

def person(c, k, t):
    """From behind, on their own sofa. 480 wide, the sofa's foot at y 0."""
    shake = math.sin(t * 34) * 5 * seg(t, T.LAUGH, T.LAUGH + .1) * (1 - seg(t, T.LAUGH + .7, T.LAUGH + 1.1))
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


def friends(c, t):
    a = T.FRIENDS; tints = (0xFFFBE3C0, 0xFFDDEBD3, 0xFFE4DDF0)
    ground(c)
    for k in range(3):
        p = seg(t, a + .05 + k * .14, a + .65 + k * .14, out)
        with at(c, 340 + k * 620, lerp(1500, 610, p)):
            room = box(-286, -350, 572, 760, 34)
            with inside(c, room):
                flat(c, box(-300, -360, 600, 800), tints[k]); flat(c, box(-300, 270, 600, 200), (0xFFE9BE8C, 0xFFB4CFA4, 0xFFBDB1D8)[k])
                show_on(c, -226, -286, 452, 254, t, 14, 8);
                with at(c, 0, 400, 1.0): person(c, k, t)
            line(c, np.vstack([room, room[:1]]), 9)
            for n in range(3):
                h = T.LAUGH + n * .16 + k * .05
                if h < t < h + 1.1:
                    q = (t - h) / 1.1; heart(c, (n - 1) * 96 + 12 * math.sin(q * 8), 70 - 210 * out(q), .9 * math.sin(min(1, q * 4) * math.pi / 2), CORAL, 1 - seg(q, .7, 1))
    for k in (0, 1):
        x = 650 + k * 620
        with at(c, x, 384, spring(clamp((t - a - 1.1 - k * .15) / .6))): pen(c, oval(0, 0, 38), YELLOW, 8); flat(c, quad([(-11, -17), (19, 0), (-11, 17)], 3), INK)
    say(c, t, a + .3, T.SCREENS - .3, SAY["friends"], 168, 88)


def heart(c, x, y, s, fill, alpha):
    with at(c, x, y, s): pen(c, curve([(0, -14), (16, -34), (38, -24), (34, 4), (0, 34), (-34, 4), (-38, -24), (-16, -34)], True), fill, 7, alpha=alpha)


# ---- every screen -------------------------------------------------------------------------------

DEVICES = [(960, 446, 700, 394), (296, 640, 384, 216), (1560, 716, 356, 200)]


def screens(c, t):
    ground(c); a = T.SCREENS; stops = [a + .5, *T.HOPS]
    now = sum(t >= s for s in T.HOPS)
    leave = seg(t, T.END - .4, T.END - .05, into)
    line(c, [(60, 842), (1860, 842)], 9, on=seg(t, a, a + .5) * (1 - leave))
    aim = DEVICES[0]
    if t >= T.HOPS[0]: aim = tuple(lerp(u, v, seg(t, T.HOPS[now - 1], T.HOPS[now - 1] + .4)) for u, v in zip(DEVICES[now - 1], DEVICES[now]))
    on = seg(t, a + .45, a + .8) * (1 - seg(t, T.END - .5, T.END - .3))
    x, y, w, h = aim
    if on > 0: flat(c, [(925, 985), (995, 985), (x + w / 2, y + h / 2), (x - w / 2, y + h / 2)], YELLOW, .5 * on, 2)
    for k, (x, y, w, h) in enumerate(DEVICES):
        p = spring(clamp((t - a - .1 - k * .13) / .7)) * (1 - leave); lamp = seg(t, stops[k], stops[k] + .3) * (1 - (seg(t, stops[k + 1], stops[k + 1] + .3) if k < 2 else 0))
        if p <= .01: continue
        with at(c, x, 842, p):
            with at(c, 0, y - 842):
                m = (22, 16, 17)[k]
                if k == 2:
                    with at(c, 150, 128, 1.5): mug(c)       # what the phone leans on
                if k == 0: line(c, [(-120, 214), (-148, 394)], 12); line(c, [(120, 214), (148, 394)], 12)
                pen(c, box(-w / 2 - m, -h / 2 - m, w + 2 * m, h + 2 * m, (24, 20, 34)[k]), (0xFF4A4340, 0xFFC9CED6, 0xFF4A4340)[k], 9)
                if k == 1: pen(c, quad([(-w / 2 - 20, h / 2 + 20), (w / 2 + 20, h / 2 + 20), (w / 2 + 62, 200), (-w / 2 - 62, 200)], 10), 0xFFDDE1E7, 9)
                if k == 2: dot(c, -w / 2 - 1, 0, 5, 0xFF8B827C)
                r = (10, 8, 20)[k]
                with inside(c, box(-w / 2, -h / 2, w, h, r)):
                    flat(c, box(-w, -h, 2 * w, 2 * h), 0xFF35323F)
                    if lamp > 0:
                        with faded(c, lamp):
                            with at(c, -w / 2, -h / 2, w / 1600): lit(c, t)
                line(c, np.vstack([(b := box(-w / 2, -h / 2, w, h, r)), b[:1]]), 7)
    look = lane(t, (T.HOPS[0], (0, -1.1)), (T.HOPS[0] + .3, (-1.4, -.8)), (T.HOPS[1], (-1.4, -.8)), (T.HOPS[1] + .3, (1.4, -.8)))
    with at(c, 960, lerp(1300, 1068, seg(t, a, a + .5, out)), .46, **squash(t, T.HOPS, .06)): back(c); front(c, .45, look, blinking(t))
    say(c, t, a + .4, T.END - .3, SAY["screens"], 140, 84)


# ---- the name -----------------------------------------------------------------------------------

def ending(c, t):
    ground(c); a = T.END
    grow = seg(t, a, a + .7, out); turn = seg(t, T.TURN, T.TURN + .4); up = seg(t, T.TURN + .5, T.TURN + 1.1)
    y, s = lerp(1068, 760, grow) - 190 * up * 1.0, lerp(.46, 1.05, grow)
    size = 340
    shade(c, 960, y + 6, lerp(120, lerp(280, 170, turn), grow), .13 * (1 - up))
    if turn < 1:
        with at(c, 960, y, s, sx=lerp(1, .62, turn), sy=lerp(1, .92, turn) * (1 + .1 * math.sin(turn * math.pi))): back(c); front(c, .3 * (1 - grow), (0, 0), .1 if t > T.TURN - .1 else blinking(t))
    if turn > .45:
        q = clamp((t - T.TURN - .2) / .7)
        with at(c, 960, y, .82 + .18 * spring(q), **squash(t, [T.TURN + .25], .07)):
            with faded(c, seg(turn, .45, .8)): badge(c, size)
    for i in range(10):         # a few strokes of joy
        q = seg(t, T.TURN + .3, T.TURN + .75, out)
        if 0 < q < 1:
            r = math.radians(i * 36 + 8); u, v = 230 + 150 * q, 230 + 90 * q + 100 * q
            line(c, [(960 + math.cos(r) * u, y - 180 + math.sin(r) * u), (960 + math.cos(r) * v, y - 180 + math.sin(r) * v)], 11 * (1 - q) + 1, (CORAL, TEAL, YELLOW)[i % 3])
    p = clamp((t - T.TURN - 1.0) / .7)
    if p > 0:
        with at(c, 960, 748, .8 + .2 * spring(p)): text(c, "Anibeam", 0, 0, 168, INK, BRAND, min(1, p * 5))
    say(c, t, T.TURN + 1.45, 99, SAY["end"], 852, 66)
    b = seg(t, T.TURN + 2.1, T.TURN + 2.5)
    text(c, "anibeam.app", 960, 944, 46, 0xFFC67A00, TALK, b); text(c, SAY["facts"], 960, 1012, 34, 0xFF7B7168, SMALL, b)


# ---- a frame ------------------------------------------------------------------------------------

def wipe(c, t, at_, fill, x=960, y=1100):
    """A blot of the next scene's paper grows over this one."""
    p = seg(t, at_ - .4, at_, into)
    if 0 < p: flat(c, oval(x, y, 1500 * p), fill, 1, 6)


def draw(c, t):
    hand.boil = int(t * 6)
    if t < T.PLAY + .1:
        opening_scene(c, t)
        if t > T.PICK + .1: dark_room(c, t)
        picking(c, t)
    elif t < T.REMEMBER: dark_room(c, t); wipe(c, t, T.REMEMBER, 0xFFD8EBF2)
    elif t < T.FRIENDS: remember(c, t); wipe(c, t, T.FRIENDS, PAPER)
    elif t < T.SCREENS: friends(c, t); wipe(c, t, T.SCREENS, PAPER)
    elif t < T.END: screens(c, t)
    else: ending(c, t)


def frame(t, height):
    s = skia.Surface(round(height * 16 / 9), height); c = s.getCanvas(); c.scale(height / H, height / H); draw(c, t)
    return s.makeImageSnapshot()


def part(job):
    n, a, b, height, fps, folder = job; out_ = pathlib.Path(folder) / f"{n:03d}.mp4"
    enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", f"{round(height * 16 / 9)}x{height}", "-r", str(fps), "-i", "-",
                            "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "medium", "-crf", "17", "-threads", "2",
                            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", str(out_)], stdin=subprocess.PIPE)
    for i in range(a, b): enc.stdin.write(frame(i / fps, height).toarray(colorType=skia.kRGBA_8888_ColorType).tobytes())
    enc.stdin.close()
    if enc.wait(): raise SystemExit(f"part {n} did not encode")
    return n


def still(job): folder, t, height = job; frame(t, height).save(f"{folder}/{t:06.2f}.png")


def main():
    if sys.argv[1] == "--still":
        pathlib.Path(sys.argv[2]).mkdir(parents=True, exist_ok=True)
        with Pool(5) as pool: pool.map(still, [(sys.argv[2], float(t), 720) for t in sys.argv[3:]], 1)
        return
    height, fps = (int(v) for v in sys.argv[2:4]) if len(sys.argv) > 3 else (1080, 60)
    folder = build / f"parts-{height}"; folder.mkdir(parents=True, exist_ok=True)
    jobs = [(n, n * fps, (n + 1) * fps, height, fps, str(folder)) for n in range(int(T.LENGTH))]
    with Pool(6) as pool:
        for n in pool.imap_unordered(part, jobs, 1): print(n, end=" ", flush=True)
    (folder / "parts.txt").write_text("".join(f"file '{n:03d}.mp4'\n" for n, *_ in jobs))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", str(folder / "parts.txt"), "-c", "copy", sys.argv[1]], check=True)


if __name__ == "__main__": main()
