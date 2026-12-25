#!/usr/bin/env python3
"""The film again in the look of anibeam.app. Its story, timing, words and drawn shows are ../story's.

It is day until an episode plays, and the lights go down for that. There is no colour in it until
Anibeam arrives; from then on the yellow light is always Anibeam's.

usage: beams.py <out.mp4> [height fps]     beams.py --still <dir> <t>..."""
from light import *
import film as story
from film import SAY, WATCHED, slot, rooms
from logos import _A, _L, _MAL
import timeline as T

CHIP = 0xFF454954
DAY.update({0x454954: 0xE4E0D6, 0x343843: 0xAFBBD0, 0x23262E: 0xA0ADC5, 0x4C515F: 0xD5DDEA, 0x2F333D: 0xBAC6DA, 0x0B0D11: 0xFFFDF9, 0x15171C: 0xF3EFE5})
DIM = 0xFF6A62B8         # what a screen showing the cafe throws on a dark room


# ---- the mess -----------------------------------------------------------------------------------

def sheet(c, i, lift=0.0):
    """A file, its middle at the origin."""
    name = SAY["files"][i]; w = max(300, wide(name, 26, MONO) + 100)
    slab(c, -w / 2, -37, w, 74, 15, S4, S3, .7, .15)
    c.drawRRect(rrect(-w / 2 + 14, -23, 46, 46, 10), paint(CHIP)); c.drawPath(shape(quad([(-w / 2 + 30, -11), (-w / 2 + 49, 0), (-w / 2 + 30, 11)], 3)), paint(FG2))
    text(c, name, -w / 2 + 78, 9, 26, FG, MONO, .92)


# A pile that is untidy but can be read, and nothing falls off it
REST = [(14, -196, 3), (-46, -246, -7), (40, -300, 9), (-26, -352, -3), (52, -408, -12), (-34, -458, 6), (30, -512, -5), (-8, -566, 10)]
story.paper, story.REST, story.FELL = sheet, REST, None


def folder(c, open_=0.0, alpha=1.0, filling=None):
    if alpha <= 0: return
    def part_(pts, top, low, y0):
        s = shape(pts); c.drawPath(s, fade([(0, top), (1, low)], (0, y0), (0, 0), alpha)); c.save(); c.clipPath(s, True); c.drawPath(s, paint(WHITE, .2 * alpha, 0, 3)); c.restore()
    c.drawRRect(rrect(-230, -30, 460, 40, 20), paint(0xFF000000, .6 * alpha, 26))
    part_(quad([(-236, -300), (-226, -344), (-70, -344), (-44, -300), (236, -300), (236, 0), (-236, 0)], [10, 26, 26, 6, 26, 26, 26]), 0xFF343843, 0xFF23262E, -344)
    if filling: filling()
    top, lean = -250 + 92 * open_, 34 * open_
    part_(quad([(-240 - lean, top), (240 + lean, top), (236, 0), (-236, 0)], [22, 22, 26, 26]), 0xFF4C515F, 0xFF2F333D, top)
    text(c, SAY["label"], 0, top * .5 + 15, 44, FG, BOLD, alpha, .5)


AT = (1244, 850, 1.04)


def spot(x, y): return AT[0] + x * AT[2], AT[1] + y * AT[2]


def mess(c, t):
    come = way(t, .15, 1.1); x, y, s = AT
    with at(c, x, y + 60 * (1 - come), s):
        folder(c, way(t, T.MESSY - .2, T.MESSY + .4), come, lambda: story.pile(c, t))
    c.drawRect(skia.Rect.MakeWH(860, H), fade([(0, BG), (.74, BG), (1, BG & 0xFFFFFF)], (0, 0), (860, 0)))       # nothing flies through the words
    for n, k in enumerate(T.POKES):
        q = way(t, k + .06, k + .5) * (1 - way(t, k + 1.1, k + 1.35))
        if q > 0:
            qx, qy = spot((330, 356, -330)[n], (-560, -400, -330)[n])
            with at(c, qx, qy + 16 * (1 - q), .7 + .3 * q): slab(c, -38, -38, 76, 76, 20, S4, S3, .8, .16, q); text(c, "?", 0, 17, 50, FG, BOLD, q, .5)
    if t > T.HUNT:
        k = T.POKES; px, py = spot(*lane(t, (T.HUNT, (480, 260)), (k[0] - .1, (90, -545)), (k[0] + .3, (90, -615)), (k[1] - .1, (190, -430)), (k[1] + .3, (190, -500)), (k[2] - .1, (-150, -230)), (k[2] + .3, (-150, -300)), (T.MEET - .4, (300, -60))))
        pointer(c, px, py, t - max([v for v in k if t > v - .1] or [99]))
    for a, b, key in ((.5, T.MESSY - .2, "folder"), (T.MESSY + .1, T.HUNT - .1, "messy"), (T.HUNT + .2, T.MEET - .5, "hunt")): say(c, t, a, b, SAY[key], 150, 500, 94, 700)


# ---- Anibeam ------------------------------------------------------------------------------------

RAYS = [(-560, 1.0, .5, 1), (-390, .8, .55, 0), (-215, 2.4, .8, 1), (-95, 1.1, 1, 0), (40, 1.7, 1, 0), (175, .8, .7, 0), (330, 2.8, .8, 1), (480, 1.0, .6, 0), (640, 1.4, .5, 0)]


def rays(c, t, start, x=960, y=400, alpha=1.0):
    """The logo's speed lines, shot across the page one after another."""
    glow(c, x, y, 900 * way(t, start, start + .8), YELLOW, .2 * alpha, 620)
    for i, (off, size, a, blurred) in enumerate(RAYS):
        shot = start + (i * 5 % 9) * .035
        beam(c, x + off * .5, y + off * .866, 3000, way(t, shot, shot + .7), size, a * alpha, ((t - shot) * .32 + i * .23) % 1.6, blur=bool(blurred))


def meet(c, t):
    a = T.MEET; gone = way(t, T.LIBRARY - .1, T.LIBRARY + .5); rays(c, t, a - .4, alpha=1 - gone)
    p, q, leave = way(t, a + .05, a + .75), way(t, T.NAME - .2, T.NAME + .6), way(t, T.LIBRARY - .3, T.LIBRARY, into)
    if t < T.OPEN: mark(c, 960, 372 + 50 * (1 - p), 250 * (.7 + .3 * p), p, p)
    text(c, "Anibeam", 960, 742 + 70 * (1 - q) - 30 * leave, 236, FG, NAME, q * (1 - leave), .5)
    r = way(t, T.NAME + .25, T.NAME + 1.05); text(c, SAY["meet"], 960, 862 + 40 * (1 - r) - 30 * leave, 60, FG, HEAD, r * (1 - leave), .5)


GLYPHS = ([[(-19, 0), (0, -18), (19, 0)], [(-13, -4), (-13, 18), (13, 18), (13, -4)]],
          [[(-20, -7), (0, -18), (20, -7), (0, 4), (-20, -7)], [(-20, 4), (0, 15), (20, 4)]],
          [[(-18, -14), (18, -14), (18, 18), (-18, 18), (-18, -14)], [(-18, -4), (18, -4)], [(-8, -20), (-8, -12)], [(8, -20), (8, -12)]],
          [curve([(0, 18), (-19, -2), (-11, -16), (0, -6), (11, -16), (19, -2), (0, 18)])])


def app(c, t, landed=lambda i: 1.0, first=0, press=0.0):
    """The app with its library open, 1422 by 800. Whoever draws it rounds the corners."""
    c.drawRect(skia.Rect.MakeWH(1422, 800), paint(0xFF0B0D11)); c.drawRect(skia.Rect.MakeWH(106, 800), paint(0xFF15171C)); c.drawRect(skia.Rect.MakeXYWH(105, 0, 1.5, 800), paint(WHITE, .06))
    mark(c, 53, 60, 62)
    for k, y in enumerate((150, 226, 302, 378)):
        if k == 1: c.drawRRect(rrect(21, y - 32, 64, 64, 16), paint(S3))
        for g in GLYPHS[k]: stroke(c, np.array(g) + (53, y), 3.6, FG if k == 1 else FG3)
    text(c, SAY["library_title"], 150, 82, 52)
    for n in range(8):
        i = (n + first) % 8; p = landed(i); x, y = slot(n)
        if p <= 0: c.drawRRect(rrect(x, y, 240, 360, 17), paint(S0)); hair(c, x, y, 240, 360, 17, .07); continue
        poster(c, i, x + 120, y + 180, 240 * (1 - (.03 * press if n == 0 else 0)), shadow=.5)
        q = clamp(p * 2 - .4); seen, all_ = WATCHED[i]; step = 245 / all_
        text(c, SAY["shows"][i], x, y + 398, 28, FG, BOLD, q); text(c, f"{seen} of {all_}", x, y + 431, 23, FG3, PLAIN, q)
        for k in range(all_): c.drawRRect(rrect(x + k * step, y + 448, step - 5, 11, 5.5), paint(SEEN if k < seen else WHITE, clamp(p * 3 - .8 - k * .1) * (1 if k < seen else .17)))


WIN = (590, 216, .865)


def on_page(i): (x, y), (wx, wy, s) = slot(i), WIN; return wx + s * (x + 120), wy + s * (y + 180)


LAMP = (432, 560)


def cone(c, on, alpha=1.0, lamp=LAMP, wall=WIN[0], tall=346):
    """The site's lamp: a point of light that throws the window onto the page."""
    if on <= 0: return
    far = lerp(lamp[0], wall + 12, on); half = tall * on
    p = fade([(0, 0xB0FDC901), (.5, 0x66FDC901), (1, 0x38FDC901)], lamp, (wall, lamp[1]), alpha); p.setMaskFilter(skia.MaskFilter.MakeBlur(skia.kNormal_BlurStyle, 7))
    c.drawPath(shape([lamp, (far, lamp[1] - half), (far, lamp[1] + half)]), p)
    glow(c, *lamp, 90, YELLOW, .8 * alpha); c.drawCircle(*lamp, 7, paint(HOT, alpha))


def library(c, t):
    a = T.OPEN; go = way(t, a, a + .75, swap); wx, wy, ws = WIN; ix, iy = wx + 53 * ws, wy + 60 * ws
    grown, slide = way(t, a + .5, a + 1.15), way(t, a + .55, a + 1.3); gone = [t > land - .7 for land in T.LANDS]
    busy = way(t, T.LANDS[0] - 1.0, T.LANDS[0] - .5) * (1 - way(t, T.LANDS[-1] + .1, T.LANDS[-1] + .7))
    if grown > 0:
        glow(c, wx + 615, wy + 346, 960 * grown, YELLOW, .1 + .12 * busy, 620)
        with at(c, 0, 26 * (1 - grown)):
            cone(c, busy, busy)
            c.drawRRect(rrect(wx + 10, wy + 40, 1422 * ws - 20, 800 * ws, 24), paint(0xFF000000, .7 * grown, 40))
            with within(c, wx, wy, 1422 * ws, 800 * ws, 22), faded(c, grown), at(c, wx, wy, ws): app(c, t, lambda i: clamp((t - T.LANDS[i]) / .5), press=math.sin(clamp((t - T.PICK) / .25) * math.pi))
            hair(c, wx, wy, 1422 * ws, 800 * ws, 22, .13 * grown)
    if slide > 0:
        def left():
            for i in range(8):
                if not gone[i]:
                    fx, fy, r = REST[i]
                    with at(c, fx * .5, fy, r=r): sheet(c, i)
        fx = lerp(-420, 270, slide)
        with at(c, fx, 896, .58): folder(c, 1 - way(t, T.LANDS[-1], T.LANDS[-1] + .4), 1, left)
    for i, land in enumerate(T.LANDS):
        p = clamp((t - land + .7) / .7)
        if not 0 < p < 1: continue
        # Up out of the folder, through the lamp, and out along its light
        q = smooth(p); sx, sy = 270, 896 + REST[i][1] * .58; gx, gy = on_page(i); mx, my = 2 * LAMP[0] - (sx + gx) / 2, 2 * LAMP[1] - (sy + gy) / 2
        x, y = ((1 - q) ** 2 * u + 2 * q * (1 - q) * m + q * q * v for u, m, v in ((sx, mx, gx), (sy, my, gy)))
        show = clamp((q - .46) / .2)
        with within(c, wx, wy, 1422 * ws, 800 * ws, 22) if x > wx + 130 else faded(c, 1):
            if show < 1:
                with at(c, x, y, lerp(.62, .5, show), lerp(REST[i][2], 0, clamp(q * 2.4))), faded(c, 1 - show): sheet(c, i)
            poster(c, i, x, y, lerp(120, 240 * ws, clamp((q - .46) / .54)), show, lift=math.sin(show * math.pi) + .3 * (1 - p))
        glow(c, x, y, 150, HOT, .7 * math.sin(show * math.pi))
    if grown < 1: mark(c, lerp(960, ix, go), lerp(372, iy, go), lerp(250, 62 * ws, go), 1, 1 - go)
    say(c, t, a + 1.0, T.PICK - .1, SAY["library"], 150, 150, 80)


def picking(c, t):
    p, gone = way(t, T.PICK - .85, T.PICK - .1, swap), seg(t, T.PICK + .35, T.PICK + .6)
    if p > 0 and gone < 1: gx, gy = on_page(0); pointer(c, lerp(1250, gx + 16, p), lerp(1130, gy + 40, p), t - T.PICK, 1 - gone)


# ---- watching -----------------------------------------------------------------------------------

SCREEN = (296, 204, 1328, 747)
ASIDE, TV = (134, 408, 480, 270), (844, 272, 964, 542)       # where the window goes when the episode moves to the television
CASTING = [curve([(2, 8), (2, 5.2), (4, 4)], each=6), [(4, 4), (20, 4)], curve([(20, 4), (21.6, 4.6), (22, 6)], each=6), [(22, 6), (22, 18)], curve([(22, 18), (21.4, 19.6), (20, 20)], each=6), [(20, 20), (14, 20)],
           oval(2, 20, 9, 8.6, 270, 360), oval(2, 20, 4.6, 4.6, 270, 360), [(2, 20), (2.01, 20)]]


def cast_icon(c, x, y, size, fill=FG, alpha=1.0):
    with at(c, x, y, size / 24), at(c, -12, -12):
        for pts in CASTING: stroke(c, pts, 2, fill, alpha)


def television(c, t):
    """It stands in the dark until the light from the window gets there."""
    p = way(t, T.CAST + .2, T.CAST + .95)
    if p <= 0: return
    x, y, w, h = TV; on = way(t, T.ONTV, T.ONTV + .35); floor = y + h + 74
    with at(c, 0, 60 * (1 - p)), faded(c, p):
        c.drawRect(skia.Rect.MakeXYWH(60, floor, 1800, 1.6), fade([(0, 0x00FFFFFF), (.5, 0x44FFFFFF), (1, 0x00FFFFFF)], (60, 0), (1860, 0)))
        glow(c, x + w / 2, y + h / 2, w * .95, DIM, .6 * on, h * 1.1); cone(c, way(t, T.CAST + .7, T.ONTV + .1, swap), 1 - .35 * way(t, T.ONTV + .3, T.ONTV + 1), (ASIDE[0] + ASIDE[2] + 30, y + h / 2), x - 14, h / 2)
        c.drawRRect(rrect(x + 60, floor - 8, w - 120, 22, 11), paint(0xFF000000, .7, 14))
        for u, s in ((x + 170, -1), (x + w - 170, 1)): stroke(c, [(u, y + h + 8), (u + s * 34, floor - 5)], 11, S4)
        slab(c, x - 13, y - 13, w + 26, h + 26, 18, S4, S2, .9, .2)
        with within(c, x, y, w, h, 7):
            c.drawColor(0xFF060709)
            if on > 0:
                with faded(c, on):
                    with at(c, x, y, w / 1600): story.lit(c, t)
                    subtitle(c, t, x + w / 2, y + h - 34, 34, T.ONTV + .5)
            flash = math.sin(clamp((t - T.ONTV) / .5) * math.pi)
            if flash > 0: glow(c, x, y + h / 2, w * 1.1, HOT, .5 * flash, h)


def subtitle(c, t, x, y, size, start):
    s = way(t, start, start + .25) * (1 - way(t, T.REMEMBER - .5, T.REMEMBER - .3))
    if s > 0: ww = wide(SAY["subtitle"], size) + size * 1.2; c.drawRRect(rrect(x - ww / 2, y - size * 1.14, ww, size * 1.62, size / 3), paint(0xFF07080A, .78 * s)); text(c, SAY["subtitle"], x, y, size, FG, BOLD, s, .5)


def show_on(c, x, y, w, h, t, r=18):
    with within(c, x, y, w, h, r), at(c, x, y, max(w / 1600, h / 900)): story.lit(c, t)
    hair(c, x, y, w, h, r, .14)


def watching(c, t):
    p = way(t, T.PICK + .12, T.PLAY + .5, swap); c.drawRect(skia.Rect.MakeWH(W, H), paint(BG, way(t, T.PICK + .1, T.PLAY + .15)))
    if p >= 1: ground(c)
    gx, gy = on_page(0); s = 240 * WIN[2]; x, y, w, h = (lerp(a, b, p) for a, b in zip((gx - s / 2, gy - s * .75, s, s * 1.5), SCREEN))
    away = way(t, T.CAST + .15, T.CAST + .9, swap); x, y, w, h = (lerp(a, b, away) for a, b in zip((x, y, w, h), ASIDE)); television(c, t)
    glow(c, x + w / 2, y + h / 2, w * .95 * p + 1, DIM, .42 * way(t, T.PLAY, T.PLAY + .9) * (1 - .6 * away), h * 1.02)
    c.drawRRect(rrect(x + 10, y + 34, w - 20, h, 22), paint(0xFF000000, .65, 36))
    with within(c, x, y, w, h, 20):
        with at(c, x, y, max(w / 1600, h / 900)): story.lit(c, t)
        if p < 1:
            k = max(w / 660, h / 990); a = skia.Paint(AntiAlias=True); a.setAlphaf(1 - seg(p, .35, .85))
            c.drawImageRect(art(0), skia.Rect.MakeWH(660, 990), skia.Rect.MakeXYWH(x + w / 2 - 330 * k, y, 660 * k, 990 * k), FINE, a)
        controls(c, t)
        cut_ = (t - T.SKIPPED + .08) / .5       # the skip goes past as light
        if 0 < cut_ < 1:
            for d, z in ((-260, 2.2), (0, 3.4), (240, 1.6)): beam(c, x + w * lerp(-.2, 1.2, cut_) + d, y + h / 2, 2200, 1, z, math.sin(cut_ * math.pi))
        left = way(t, T.ONTV - .15, T.ONTV + .3)       # the picture has gone to the television
        if left > 0: c.drawRect(skia.Rect.MakeXYWH(x, y, w, h), paint(0xFF0B0D11, .86 * left)); glow(c, x + w / 2, y + h / 2, 170, YELLOW, .35 * left); cast_icon(c, x + w / 2, y + h / 2, 92, YELLOW, left)
    hair(c, x, y, w, h, 20, .14)
    say(c, t, T.PLAY + .3, T.CAST - .2, SAY["play"], 296, 146, 80); say(c, t, T.CAST + .3, T.REMEMBER - .3, SAY["cast"], 134, 160, 88)


def controls(c, t):
    x, y, w, h = SCREEN; a = way(t, T.PLAY + .5, T.PLAY + .9) * (1 - way(t, T.CAST + .1, T.CAST + .3))
    if a > 0:
        c.drawRect(skia.Rect.MakeXYWH(x, y + h - 220, w, 220), fade([(0, 0x0007080A), (1, 0xD007080A)], (0, y + h - 220), (0, y + h), a))
        slab(c, x + 20, y + 18, 88 + wide(SAY["shows"][0], 27), 80, 16, 0xE01C1E24, 0xE016181E, 0, .1, a)
        stroke(c, [(x + 52, y + 45), (x + 39, y + 58), (x + 52, y + 71)], 4, FG, a); text(c, SAY["shows"][0], x + 78, y + 53, 27, FG, BOLD, a); text(c, SAY["episode"], x + 78, y + 82, 20, FG2, PLAIN, a)
        l, r, by = x + 44, x + w - 44, y + h - 52; i0, i1 = l + 30, l + 390; jump = way(t, T.SKIPPED - .05, T.SKIPPED + .4, swap); now = lerp(lerp(i0, i0 + 95, clamp((t - T.PLAY) / 3.6)), i1, jump)
        c.drawRRect(rrect(l, by - 4, r - l, 8, 4), paint(WHITE, .24 * a)); c.drawRRect(rrect(i0, by - 4, i1 - i0, 8, 4), paint(YELLOW, .95 * a)); c.drawRRect(rrect(l, by - 4, now - l, 8, 4), paint(DONE, a))
        if 0 < jump < 1: glow(c, now - 40, by, 170, YELLOW, .9 * a, 34)
        c.drawCircle(now, by, 12, paint(WHITE, a))
        b = way(t, T.SKIP - .1, T.SKIP + .3) * (1 - way(t, T.SKIPPED + .12, T.SKIPPED + .35)); tapped = math.sin(clamp((t - T.SKIPPED + .1) / .2) * math.pi)
        if b > 0:
            with at(c, x + w - 172, by - 74 + 22 * (1 - b), 1 - .04 * tapped):
                c.drawRRect(rrect(-128, -20, 256, 66, 16), paint(0xFF000000, .5 * b, 18)); c.drawRRect(rrect(-128, -34, 256, 68, 16), paint(FG, b))
                for k in (0, 1): c.drawPath(shape(quad([(-100 + k * 17, -12), (-82 + k * 17, 0), (-100 + k * 17, 12)], 2)), paint(INK, b))
                text(c, SAY["button"], -48, 11, 31, INK, BOLD, b)
        bx, cy = x + w - 62, y + 58; hit = math.sin(clamp((t - T.CAST + .1) / .2) * math.pi)
        with at(c, bx, cy, 1 - .06 * hit): slab(c, -42, -40, 84, 80, 16, 0xE01C1E24, 0xE016181E, 0, .1 + .3 * hit, a); cast_icon(c, 0, 0, 42, FG if t < T.CAST else YELLOW, a)
        m = way(t, T.SKIPPED - .75, T.SKIPPED - .1, swap); on = way(t, T.CAST - .75, T.CAST - .1, swap); one = x + w - 128, by - 66
        if m > 0: pointer(c, lerp(lerp(x + w - 420, one[0], m), bx + 8, on), lerp(lerp(y + h + 60, one[1], m), cy + 10, on), t - (T.SKIPPED if t < T.CAST - .5 else T.CAST) + .04, min(1, m * 3) * a)


# ---- lists --------------------------------------------------------------------------------------

def badge(c, k, x, y, size):
    """AniList's or MyAnimeList's mark, straight from the paths."""
    with within(c, x, y, size, size, size * .22), at(c, x, y, size / 200):
        c.drawColor((0xFF1E2A38, 0xFF2F52A2)[k])
        for pts, fill in ([(_L, 0xFF02A9FF), (_A, WHITE)] if k == 0 else [(m, WHITE) for m in _MAL]):
            p = skia.Path(); p.setFillType(skia.PathFillType.kEvenOdd)
            for o in pts: p.addPoly([skia.Point(float(u), float(v)) for u, v in o], True)
            c.drawPath(p, paint(fill))


def remember(c, t):
    """An episode ends, and a line of light carries that to each list."""
    a = T.REMEMBER; say(c, t, a + .1, T.FRIENDS - .3, SAY["remember"], 134, 160, 88); p = way(t, a, a + .7)
    with at(c, 960, 340 + 70 * (1 - p)), faded(c, p):
        slab(c, -520, -104, 1040, 208, 34, S2, S1, .8); show_on(c, -496, -80, 284, 160, a, 16)
        text(c, SAY["shows"][0], -176, -4, 56); text(c, SAY["episode"], -176, 50, 38, FG3, PLAIN)
        done = way(t, T.TICK, T.TICK + .35); c.drawCircle(420, 0, 46, paint(FG4, 1 - done, 0, 6))
        if done > 0:
            with at(c, 420, 0, .8 + .2 * done): c.drawCircle(0, 0, 50, paint(DONE, done)); stroke(c, [(-21, 1), (-6, 17), (22, -16)], 9, 0xFFFFFFFF, done)
    for k, side in enumerate((-1, 1)):
        q, hit = way(t, a + .2 + k * .1, a + .9 + k * .1), T.LISTS[k]; new = way(t, hit, hit + .45, swap); flash = way(t, hit, hit + .12) * (1 - way(t, hit + .3, hit + 1.1))
        path = curve([(960 + side * 150, 462), (960 + side * 160, 530), (960 + side * 416, 530), (960 + side * 426, 598)]); on = seg(t, hit - .5, hit)
        if on > 0:
            wire(c, path, on, 9); spark(c, path, on, 1.4)
            if on >= 1: stroke(c, [(960 + side * 426 + u, 598 + v) for u, v in ((-24, -26), (0, 0), (24, -26))], 9, YELLOW)
        with at(c, 960 + side * 426, 622 + 80 * (1 - q)), faded(c, q):
            slab(c, -400, 0, 800, 290, 34, S2, S1, .8); hair(c, -400, 0, 800, 290, 34, flash, DONE, 5)
            badge(c, k, -356, 44, 100); text(c, SAY["lists"][k], -226, 114, 58)
            total = "/ 12"; tx = 356 - wide(total, 40, PLAIN); text(c, total, tx, 112, 40, FG3, PLAIN)
            c.save(); c.clipRect(skia.Rect.MakeXYWH(tx - 90, 46, 80, 92))
            text(c, "2", tx - 18, 113 - 92 * new, 70, FG, BOLD, 1, 1); text(c, "3", tx - 18, 205 - 92 * new, 70, DONE, BOLD, 1, 1); c.restore()
            for i in range(12):
                x = -356 + i * 60; c.drawRRect(rrect(x, 196, 50, 36, 11), paint(WHITE, .1))
                if i < 2: c.drawRRect(rrect(x, 196, 50, 36, 11), paint(YELLOW))
                if i == 2 and new > 0:
                    with at(c, x + 25, 214, .5 + .5 * new): c.drawRRect(rrect(-25, -18, 50, 36, 11), paint(DONE, new))


def lerp_colour(a, b, p): a, b = tone(a), tone(b); return sum(round(lerp(a >> s & 255, b >> s & 255, p)) << s for s in (24, 16, 8, 0))


# ---- friends ------------------------------------------------------------------------------------

THEM, WHO = (397, 960, 1523), (YELLOW, DONE, 0xFF4DB8FF)


def person(c, k, t, x, y, light):
    """Someone from behind in the light of their screen, on a sofa. The sofa's foot is at (x, y)."""
    shake = math.sin(t * 34) * 4 * seg(t, T.RESUMED + .85, T.RESUMED + .95) * (1 - seg(t, T.RESUMED + 1.6, T.RESUMED + 1.95))
    def solid(pts, top=0xFF2B2D38, low=0xFF101116, rim=.75):
        s = shape(pts); a, b = pts[:, 1].min(), pts[:, 1].max(); c.drawPath(s, fade([(0, top), (1, low)], (0, a), (0, b)))
        e = fade([(0, 0xFFB9B1FF), (.55, 0x00B9B1FF)], (0, a), (0, b), rim * light); e.setStyle(skia.Paint.kStroke_Style); e.setStrokeWidth(5); c.save(); c.clipPath(s, True); c.drawPath(s, e); c.restore()
    with at(c, x, y + shake + 4 * math.sin(t * 1.8 + k), 1.0):
        solid(curve([(-104, 10), (-98, -96), (-50, -136), (50, -136), (98, -96), (104, 10)], True))
        hair_ = (0xFF7A4A3E, 0xFF33302F, 0xFF2B2D38)[k]
        if k == 0: solid(oval(0, -300, 34), hair_, 0xFF3A2520)
        solid(curve([(-70, -196), (-56, -262), (0, -282), (56, -262), (70, -196), (46, -140), (-46, -140)], True), hair_, (0xFF1F1614, 0xFF101116, 0xFF101116)[k])
        if k == 1:
            stroke(c, oval(0, -206, 80, 88, 190, 350), 12, 0xFF3A3D49); stroke(c, oval(0, -206, 83, 91, 200, 340), 3, 0xFFB9B1FF, .5 * light)
            for s in (-1, 1): c.drawRRect(rrect(s * 78 - 15, -224, 30, 58, 13), paint(DONE, .55 + .45 * light))
        if k == 2: solid(curve([(-74, -210), (-64, -276), (0, -298), (64, -276), (74, -210), (0, -226)], True), 0xFF3F5E78, 0xFF23394A)
    with at(c, x, y): slab(c, -222, -78, 444, 150, 34, 0xFF24262E, 0xFF121419, .6, .1)


def heart(c, x, y, s, alpha):
    with at(c, x, y, s): p = shape(curve([(0, -14), (16, -34), (38, -24), (34, 4), (0, 34), (-34, 4), (-38, -24), (-16, -34)], True)); glow(c, 0, 0, 80, 0xFFFF6F61, .5 * alpha); c.drawPath(p, paint(0xFFFF7A6B, alpha))


def link(c, x, y, s, alpha):
    """The join link, on its way."""
    glow(c, x, y, 190 * s, YELLOW, .6 * alpha)
    with at(c, x, y, s):
        c.drawRRect(rrect(-62, -36, 124, 72, 36), paint(YELLOW, alpha))
        for d in (-15, 15): c.save(); c.translate(d, 0); c.rotate(-24); c.drawRRect(rrect(-23, -11, 46, 22, 11), paint(INK, alpha, 0, 6)); c.restore()


def friends(c, t):
    a = T.FRIENDS
    for k, x in enumerate(THEM):
        p = way(t, a - .05 + k * .1, a + .7 + k * .1); paused, now = rooms(k, t)
        if p <= 0: continue
        on = 1.0 if k == 0 else way(t, T.JOINED[k], T.JOINED[k] + .3); stop, go = T.PAUSED + k * T.RUN, T.RESUMED + (2 - k) * T.RUN; light = on * (.45 if paused else 1)
        with at(c, 0, 80 * (1 - p)), faded(c, p):
            with night(False):
                slab(c, x - 263, 236, 526, 714, 34, S2, S0, .8, .1)
                with within(c, x - 263, 236, 526, 714, 34):
                    glow(c, x, 420, 480, DIM, .55 * light, 420)
                    if on < 1: c.drawRRect(rrect(x - 231, 272, 462, 260, 14), paint(0xFF08090C)); hair(c, x - 231, 272, 462, 260, 14, .1)
                    if on > 0:
                        with faded(c, on): show_on(c, x - 231, 272, 462, 260, now, 14)
                    if paused: c.drawRRect(rrect(x - 231, 272, 462, 260, 14), paint(0xFF07080A, .55))
                    shown = way(t, stop, stop + .25) * (1 - way(t, go + .4, go + .65))
                    if shown > 0:
                        with at(c, x, 402, .75 + .25 * shown):
                            c.drawCircle(0, 0, 46, paint(FG, shown))
                            if paused: [c.drawRRect(rrect(u, -19, 11, 38, 3), paint(INK, shown)) for u in (-17, 6)]
                            else: c.drawPath(shape(quad([(-11, -21), (22, 0), (-11, 21)], 3)), paint(INK, shown))
                    person(c, k, t, x, 936, light)
            for n in range(3):
                h = T.RESUMED + .85 + n * .16 + k * .05
                if h < t < h + 1: q = t - h; heart(c, x + (n - 1) * 100 + 12 * math.sin(q * 8), 650 - 190 * out(q), .8 * math.sin(min(1, q * 4) * math.pi / 2), 1 - seg(q, .6, 1))
    l, m, r = THEM; path = curve([(l, 534), (l + 60, 606), ((l + m) / 2, 650), (m - 60, 606), (m, 534), (m + 60, 606), ((m + r) / 2, 650), (r - 60, 606), (r, 534)])
    on = clamp((t - T.JOINED[0] - .1) / (T.JOINED[2] - T.JOINED[0] - .1)); wire(c, path, on, 7)
    for k, x in enumerate(THEM):
        if on >= k * .5 and on > 0: c.drawRRect(rrect(x - 22, 526, 44, 16, 8), paint(YELLOW))
    held = way(t, T.JOINED[0] - .3, T.JOINED[0] + .1) * (1 - way(t, T.JOINED[2] + .1, T.JOINED[2] + .35))
    if held > 0: link(c, *along(path, on), .7 + .3 * held, held)
    spark(c, path, (t - T.PAUSED) / (2 * T.RUN), 1.7); spark(c, path, 1 - (t - T.RESUMED) / (2 * T.RUN), 1.7)
    for k, press in ((0, T.PAUSED), (2, T.RESUMED)):
        q, gone = way(t, press - .8, press - .1, swap), way(t, press + .5, press + .8)
        if q > 0 and gone < 1: pointer(c, lerp(THEM[k] + 130, THEM[k] + 10, q), lerp(1120, 412, q), t - press, 1 - gone)
    say(c, t, a + .1, T.PAUSED - .3, SAY["friends"], 134, 160, 88); say(c, t, T.PAUSED, T.LOCAL - .3, SAY["together"], 134, 160, 88)


# ---- one computer, or all of them ---------------------------------------------------------------

FLOOR = 720
PLACES = ((384, 490), (948, 530), (1618, 320))


def device(c, k, x, w, t, on, first):
    with night(False):
        h = w * 9 / 16; m = (13, 15, 11)[k]; up = (22, 78, 8)[k]; y = FLOOR - up - h - m
        c.drawRRect(rrect(x - w * .55, FLOOR - 6, w * 1.1, 20, 10), paint(0xFF000000, .7, 14))
        if k == 1:
            c.drawPath(shape(quad([(x - 30, FLOOR - up - 4), (x + 30, FLOOR - up - 4), (x + 38, FLOOR - 8), (x - 38, FLOOR - 8)], 3)), paint(0xFF1C1E24)); slab(c, x - 92, FLOOR - 12, 184, 12, 6, S4, S3, 0, .2)
            tx = x + w / 2 + 44; slab(c, tx, FLOOR - 250, 118, 250, 16, S3, S1, .6, .14); c.drawCircle(tx + 59, FLOOR - 214, 6, paint(DONE)); glow(c, tx + 59, FLOOR - 214, 34, DONE, .6)
            for u in range(3): c.drawRRect(rrect(tx + 30, FLOOR - 70 + u * 14, 58, 4, 2), paint(WHITE, .12))
        slab(c, x - w / 2 - m, y - m, w + 2 * m, h + 2 * m, (18, 18, 30)[k], S4, S2, .7, .2)
        if k == 0: slab(c, x - w / 2 - 56, FLOOR - up, w + 112, 20, 9, 0xFF3D404B, S2, .3, .22); c.drawRRect(rrect(x - 44, FLOOR - up, 88, 7, 3.5), paint(0xFF1B1D23))
        with within(c, x - w / 2, y, w, h, (7, 7, 20)[k]):
            c.drawColor(0xFF060709)
            if on > 0:
                with day(), faded(c, on), at(c, x - w / 2, y, w / 1422): app(c, t, first=first)


def sharing(c, t):
    a = T.LOCAL; part_ = way(t, T.SHARE, T.SHARE + .8, swap); low = FLOOR + 8; X = [p[0] for p in PLACES]
    x0, w0 = lerp(960, X[0], part_), lerp(740, PLACES[0][1], part_)
    c.drawRect(skia.Rect.MakeXYWH(60, FLOOR + 6, 1800, 1.6), fade([(0, 0x00FFFFFF), (.5, 0x44FFFFFF), (1, 0x00FFFFFF)], (60, 0), (1860, 0), way(t, a, a + .6)))
    turns = [(T.SWITCHED + .15, T.PASSED, [[(X[0], low), (X[0] + 50, 870), (X[1] - 50, 870), (X[1], low)], [(X[0], low), (X[0] + 110, 990), (X[2] - 110, 990), (X[2], low)]]),
             (T.PASSED + .1, T.HOST, [[(X[1], low), (X[1] - 50, 880), (X[0] + 50, 880), (X[0], low)], [(X[1], low), (X[1] + 50, 890), (X[2] - 50, 890), (X[2], low)]]),
             (T.HOST + .1, 99, [[(960, 930), (890, 828), (X[0] + 60, 850), (X[0], low)], [(960, 930), (964, 830), (X[1], low)], [(960, 930), (1040, 828), (X[2] - 60, 850), (X[2], low)]])]
    for start, stop, wires in turns:
        shot, back = way(t, start, start + .6, swap), way(t, stop - .35, stop - .1, swap)
        if shot <= 0 or back >= 1: continue
        for pts in reversed(wires):
            pts = curve(pts); wire(c, pts, shot * (1 - back))
            if shot >= 1 and back <= 0: [spark(c, pts, (t * .6 + n / 2) % 1) for n in (0, 1)]
    arrive = way(t, T.SWITCHED + .7, T.SWITCHED + 1.1); new = T.PASSED + .75; dip = 1 - .8 * math.sin(clamp((t - new + .2) / .4) * math.pi)
    for k, (x, w) in enumerate(PLACES):
        p = way(t, a - .05 if k == 0 else T.SHARE + .2 + k * .12, a + .7 if k == 0 else T.SHARE + 1.0 + k * .12)
        if p <= 0: continue
        with at(c, 0, 60 * (1 - p)), faded(c, p): device(c, k, x0 if k == 0 else x, w0 if k == 0 else w, t, (1.0 if k == 0 else arrive) * dip, 0 if t < new else 4)
    s = way(t, a + .8, a + 1.3) * (1 - way(t, T.SWITCHED + .3, T.SWITCHED + .55))
    if s > 0:
        on = way(t, T.SWITCHED, T.SWITCHED + .25, swap); ww = wide(SAY["switch"], 44) + 236
        with at(c, 960, 880 + 30 * (1 - s)), faded(c, s):
            slab(c, -ww / 2, -62, ww, 124, 30, S3, S2, .9, .13); text(c, SAY["switch"], -ww / 2 + 44, 15, 44)
            tx = ww / 2 - 44 - 116; glow(c, tx + 58, 0, 150, YELLOW, .5 * on); c.drawRRect(rrect(tx, -32, 116, 64, 32), paint(lerp_colour(FG4, YELLOW, on))); c.drawCircle(tx + 32 + 52 * on, 0, 25, paint(WHITE))
        m = way(t, T.SWITCHED - .75, T.SWITCHED - .1, swap); px = 960 + ww / 2 - 92
        if m > 0: pointer(c, lerp(px + 260, px, m), lerp(1130, 890, m), t - T.SWITCHED, s)
    rise = way(t, T.SERVER, T.SERVER + .5)
    if rise > 0:
        with night(False), at(c, 960, 1034 + 50 * (1 - rise)), faded(c, rise): slab(c, -172, -124, 344, 124, 22, S4, S2, .9, .2); c.drawCircle(130, -34, 6, paint(DONE)); glow(c, 130, -34, 34, DONE, .6); [c.drawRRect(rrect(28 + u * 20, -92, 8, 34, 4), paint(WHITE, .13)) for u in range(6)]
    worn = way(t, T.SWITCHED + .1, T.SWITCHED + .5)
    if worn > 0:
        one, two = way(t, T.PASSED - .35, T.PASSED + .1, swap), way(t, T.HOST - .35, T.HOST + .1, swap)
        mark(c, lerp(lerp(X[0], X[1], one), 866, two), lerp(FLOOR + 40, 972, two) - 90 * math.sin(one * math.pi) - 50 * math.sin(two * math.pi), 88 * (.6 + .4 * worn), worn, .55 + .45 * math.sin(clamp(one + two if two < 1 else 0) * math.pi))
    for i, o, key in ((a + .1, T.SHARE - .2, "local"), (T.SHARE + .1, T.PASSED - .3, "share"), (T.PASSED, T.SERVER - .2, "swap"), (T.SERVER + .1, T.END - .4, "server")): say(c, t, i, o, SAY[key], 134, 160, 88)


# ---- the name -----------------------------------------------------------------------------------

#        across the beams, card width, spacing, speed, dimmed, thickness
# how far each beam is from the middle, how wide its posters are, how dim, how thick it is
LANES = [(-560, 130, .5, .8), (650, 150, .5, .8), (-330, 176, .2, 1.1), (390, 196, .12, 1.2), (30, 250, 0, 1.8)]
RIDERS = [(4, 1615, 1), (2, 1485, 2), (3, 1705, 7), (4, 1950, 4), (2, 1795, 5), (3, 1440, 3)]      # beam, where along it, which show


def ending(c, t):
    """The site's first screen: the shows ride the beams past the name."""
    a = T.END; c.save(); glow(c, W * .74, H * .58, 1000, YELLOW, .13 * way(t, a - .4, a + .6), 640); up = (math.cos(math.radians(TILT)), math.sin(math.radians(TILT)))
    for i, (off, w, dim, thick) in enumerate(LANES):
        shot = a - .42 + i * .07; on = way(t, shot, shot + .9); cx, cy = 1500 - off * up[1], 560 + off * up[0]
        beam(c, cx, cy, 2700, on, thick * 1.5, .55, blur=True); beam(c, cx, cy, 2700, on, thick, .95 - dim * .6, ((t - a) * .3 + i * .31) % 1.5)
        for n, (lane, x, show) in enumerate(RIDERS):
            if lane != i: continue
            come = way(t, a + .3 + n * .11, a + 1.4 + n * .11); d = (x - cx) / up[0] + (t - a - 3.4) * 34 - 260 * (1 - come)
            if come > 0: poster(c, show, cx + up[0] * d, cy + up[1] * d, w, come, dim=dim, lift=.12)
    c.drawRect(skia.Rect.MakeWH(1300, H), fade([(0, 0xF00E1015), (.45, 0xB00E1015), (1, 0x000E1015)], (0, 0), (1300, 0), way(t, a, a + .5)))
    def rise(s): return way(t, a + s, a + s + .8)
    p = rise(.1); mark(c, 204, 292 + 50 * (1 - p), 108, p, p)
    p = rise(.45); text(c, "Anibeam", 140, 536 + 70 * (1 - p), 236, FG, NAME, p)
    p = rise(1.2); text(c, SAY["end"], 150, 650 + 44 * (1 - p), 76, FG, HEAD, p)
    p = rise(2.0); ww = wide("anibeam.app", 38) + 76
    c.drawRRect(rrect(150, 722 + 30 * (1 - p), ww, 88, 18), paint(YELLOW, p)); text(c, "anibeam.app", 188, 779 + 30 * (1 - p), 38, INK, BOLD, p)
    p = rise(2.2); text(c, SAY["facts"], 152, 882 + 30 * (1 - p), 34, FG2, PLAIN, p); c.restore()


# ---- a frame ------------------------------------------------------------------------------------

def scroll(c, t, a, b, scene):
    """A scene arrives and leaves the way a page scrolls."""
    if not a - .25 <= t <= b: return
    gone = way(t, b - .28, b, into)
    if gone > 0:
        with at(c, 0, -70 * gone), faded(c, 1 - gone): scene(c, t)
    else: scene(c, t)


def draw(c, t):
    hand.boil = int(t * 6)       # only the episode still moves by hand
    ground(c)
    if t < T.PICK + .1 or t < T.PLAY + .6:
        scroll(c, t, 0, T.MEET, mess)
        if T.MEET - .45 < t < T.LIBRARY + .6: meet(c, t)
        if t >= T.OPEN: library(c, t)
        if t > T.PICK + .1:
            with night(): watching(c, t)
        picking(c, t)
    elif t < T.REMEMBER:
        with night(): scroll(c, t, 0, T.REMEMBER, watching)
    scroll(c, t, T.REMEMBER + .25, T.FRIENDS, remember); scroll(c, t, T.FRIENDS + .25, T.LOCAL, friends); scroll(c, t, T.LOCAL + .25, T.END, sharing)
    if t > T.END - .42: ending(c, t)


if __name__ == "__main__":
    story.X264 = ["-crf", "15", "-aq-mode", "3"]                     # dark slopes need the bits
    story.draw, story.build = draw, HERE.parent / "build/beams"      # its renderer, this picture
    story.main()
