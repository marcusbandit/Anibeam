#!/usr/bin/env python3
"""Draw the film from the captured screens, the artwork and the timeline.

usage: film.py <out.mp4>               the whole picture, no sound (render.sh adds it)
       film.py --still <dir> <t>...    single frames as PNG, for looking at

Nothing here is a recording. Every frame is drawn from its time alone, so any second can be drawn
by any process in any order, and a frame is the average of several moments inside it (motion blur).
"""
import functools, json, math, os, pathlib, subprocess, sys
os.environ["FONTCONFIG_FILE"] = str(pathlib.Path(__file__).resolve().parent / "fonts.conf")   # an empty one: the film brings its own fonts
from multiprocessing import Pool

import numpy as np
import skia
import uharfbuzz as hb

import timeline as T
from library import SHOWS, file_name
from timeline import W, H, FPS

here = pathlib.Path(__file__).resolve().parent
repo = here.parent
build, cap, cache = here / "build", here / "build/cap", here / "build/cache"
posters = repo / "site/img/posters"

GROUND, INK, SOFT, YELLOW = 0xFF07090F, 0xFFF1F3F7, 0xFF9AA0AC, 0xFFFDC901
WIN_W, WIN_H = 1440, 810        # the window in the app's own pixels; captures are twice that
RAIL, FOLD = 64, 762            # the page scrolls right of the rail and above this line
SMOOTH = skia.SamplingOptions(skia.FilterMode.kLinear, skia.MipmapMode.kLinear)
FILM_FPS = 24
FILM_FROM, FILM_TO = 316, 334   # the seconds of Sintel that play


# ---- time ---------------------------------------------------------------------------------------

def clamp(x): return 0.0 if x < 0 else 1.0 if x > 1 else x
def out_expo(x): return 1 - 2 ** (-10 * x) if x < 1 else 1.0
def out_cubic(x): return 1 - (1 - x) ** 3
def in_cubic(x): return x ** 3
def in_out(x): return 4 * x ** 3 if x < .5 else 1 - (-2 * x + 2) ** 3 / 2
def soft(x): return x * x * (3 - 2 * x)


def seg(t, a, b, ease=soft):
    """0 before a, 1 after b, eased between."""
    return ease(clamp((t - a) / (b - a)))


def lerp(a, b, p): return a + (b - a) * p


# ---- pictures -----------------------------------------------------------------------------------

@functools.lru_cache(5)
def image(path):
    return skia.Image.open(str(path)).makeRasterImage().withDefaultMipmaps()


def shot(name): return image(cap / f"{name}.png")


def rounded(img, src, w, h, radius):
    """A piece of a picture as its own small rounded image, for things that fly about."""
    s = skia.Surface(w, h)
    c = s.getCanvas()
    c.clipRRect(skia.RRect.MakeRectXY(skia.Rect.MakeWH(w, h), radius, radius), True)
    c.drawImageRect(img, src, skia.Rect.MakeWH(w, h), SMOOTH)
    return s.makeImageSnapshot().withDefaultMipmaps()


@functools.cache
def poster(key):
    img = image.__wrapped__(posters / f"{key}.webp")
    return rounded(img, skia.Rect.MakeWH(img.width(), img.height()), 320, 480, 22)


@functools.cache
def tiles(): return {int(k[5:]) - 1: r for k, r in json.loads((cap / "library-tall.where.json").read_text()).items() if k.startswith("tile-")}


@functools.cache
def tile(i):
    x, y, w, h = tiles()[i]
    return rounded(shot("library-tall"), skia.Rect.MakeXYWH(x * 2, y * 2, w * 2, h * 2), 411, 616, 28)


@functools.lru_cache(3)
def chrome(name):
    """The player's controls with their own transparency, from one shot over black and one over white."""
    b = skia.Image.open(str(cap / f"player-black-{name}.png")).toarray(colorType=skia.kRGBA_8888_ColorType).astype(np.int16)
    w = skia.Image.open(str(cap / f"player-white-{name}.png")).toarray(colorType=skia.kRGBA_8888_ColorType).astype(np.int16)
    alpha = np.clip(255 - (w[..., :3] - b[..., :3]).mean(2), 0, 255)
    out = np.empty(b.shape, np.uint8)
    out[..., 3] = np.maximum(alpha, b[..., :3].max(2))
    out[..., :3] = b[..., :3]                              # over black is already premultiplied
    out[out[..., 3] < 3] = 0
    info = skia.ImageInfo.Make(out.shape[1], out.shape[0], skia.kRGBA_8888_ColorType, skia.kPremul_AlphaType)
    return skia.Image.MakeRasterData(info, skia.Data.MakeWithCopy(out.tobytes()), out.shape[1] * 4).withDefaultMipmaps()


@functools.lru_cache(6)
def footage(n): return image.__wrapped__(cache / f"film/{n + 1:04d}.jpg")


def film_frame(sec):
    n = int((sec - FILM_FROM) * FILM_FPS + 1e-6)
    return footage(max(0, min(n, (FILM_TO - FILM_FROM) * FILM_FPS - 1)))


@functools.cache
def small_theme(stem):
    img = image.__wrapped__(cap / f"theme-{stem}.png")
    s = skia.Surface(720, 405)
    s.getCanvas().drawImageRect(img, skia.Rect.MakeWH(img.width(), img.height()), skia.Rect.MakeWH(720, 405), SMOOTH)
    return s.makeImageSnapshot().withDefaultMipmaps()


def blurred(img, light):
    """A picture turned into the light in the room: tiny, blurred, dark."""
    s = skia.Surface(96, 54)
    c = s.getCanvas()
    f = max(110 / img.width(), 66 / img.height())
    p = skia.Paint(ImageFilter=skia.ImageFilters.Blur(7, 7, skia.TileMode.kClamp),
                   ColorFilter=skia.ColorFilters.Matrix([light, 0, 0, 0, 0, 0, light, 0, 0, 0, 0, 0, light, 0, 0, 0, 0, 0, 1, 0]))
    c.drawImageRect(img, skia.Rect.MakeXYWH(48 - img.width() * f / 2, 27 - img.height() * f / 2, img.width() * f, img.height() * f), SMOOTH, p)
    big = skia.Surface(480, 270)        # enlarged smoothly once; after this it only has to move
    big.getCanvas().drawImageRect(s.makeImageSnapshot(), skia.Rect.MakeWH(480, 270), skia.SamplingOptions(skia.CubicResampler.Mitchell()))
    return big.makeImageSnapshot()


@functools.lru_cache(40)
def room_light(key, light):
    if isinstance(key, int): return blurred(footage(key), light)
    return blurred(image.__wrapped__(posters / f"{key}.webp") if (posters / f"{key}.webp").exists() else shot(key), light)


def ambient(c, key, t, alpha=1.0, light=.30):
    if alpha <= 0: return
    p = skia.Paint(Alphaf=alpha)
    c.drawImageRect(room_light(key, light), skia.Rect.MakeXYWH(-90 + 40 * math.sin(t * .3), -60 + 26 * math.cos(t * .24), W + 180, H + 120),
                    skia.SamplingOptions(skia.FilterMode.kLinear), p)


# ---- type ---------------------------------------------------------------------------------------

FONTS = repo / "apps/desktop/assets/fonts"


@functools.cache
def face(file, wdth, wght):
    path = str(FONTS / file)
    base = skia.Typeface.MakeFromFile(path)
    font = hb.Font(hb.Face(hb.Blob.from_file_path(path)))
    if wdth:
        args = skia.FontArguments()
        VP = skia.FontArguments.VariationPosition
        coords = VP.Coordinates([VP.Coordinate(0x77647468, wdth), VP.Coordinate(0x77676874, wght)])
        args.setVariationDesignPosition(VP(coords))
        base = base.makeClone(args)
        font.set_variations({"wdth": wdth, "wght": wght})
    sk = skia.Font(base, 1000)
    sk.setHinting(skia.FontHinting.kNone); sk.setSubpixel(True)
    return sk, font, hb.Face(hb.Blob.from_file_path(path)).upem


DISPLAY = ("Archivo-Variable-Regular.ttf", 68, 330)     # the app's own headings
TEXT = ("Archivo-Variable-Regular.ttf", 100, 400)
STRONG = ("Archivo-Variable-SemiBold.ttf", 100, 600)
MONO = ("B612-Regular.ttf", 0, 0)


@functools.lru_cache(4000)
def shaped(s, style):
    """The outline of a line of text at 1000 px, with the font's own kerning, and its width."""
    if not s: return skia.Path(), 0.0
    sk, font, upem = face(*style)
    buf = hb.Buffer(); buf.add_str(s); buf.guess_segment_properties()
    hb.shape(font, buf)
    path, x = skia.Path(), 0.0
    for g, at in zip(buf.glyph_infos, buf.glyph_positions):
        glyph = sk.getPath(g.codepoint)
        if glyph is not None:
            path.addPath(glyph, (x + at.x_offset) * 1000 / upem, 0)
        x += at.x_advance
    return path, x / upem


def width(s, size, style=DISPLAY): return shaped(s, style)[1] * size


def text(c, s, x, y, size, color=INK, style=DISPLAY, alpha=1.0, align=0.0):
    """align 0 starts at x, .5 centres on it, 1 ends there; y is the baseline."""
    if alpha <= 0 or not s: return
    path, w = shaped(s, style)
    c.save()
    c.translate(x - w * size * align, y); c.scale(size / 1000, size / 1000)
    p = skia.Paint(Color=color, AntiAlias=True); p.setAlphaf(p.getAlphaf() * alpha)
    c.drawPath(path, p)
    c.restore()


def caption(c, t, start, end, lines, x, y, size, color=INK, align=0.0, leading=.98):
    """Lines that rise out of their own baseline word by word, and leave the same way."""
    if not start <= t <= end + .35: return
    y -= (len(lines) - 1) * size * leading / 2 - size * .34
    k = 0
    for line in lines:
        c.save()
        c.clipRect(skia.Rect.MakeLTRB(-400, y - size * .86, W + 400, y + size * .27), True)
        at = x - width(line, size) * align
        for word in line.split(" "):
            rise = 1 - seg(t, start + k * .07, start + k * .07 + .75, out_expo)
            fall = seg(t, end + k * .02, end + k * .02 + .25, in_cubic)
            text(c, word, at, y + (rise - fall) * size * 1.2, size, color)
            at += width(word + " ", size); k += 1
        c.restore()
        y += size * leading


# ---- space --------------------------------------------------------------------------------------

LENS = 2600.0


def hold(cx=W / 2, cy=H / 2, s=1.0, rx=0.0, ry=0.0, rz=0.0, w=WIN_W, h=WIN_H):
    """The matrix that puts a w by h sheet in front of the camera: centre, scale, three turns in degrees."""
    ax, ay, az = (math.radians(v) for v in (rx, ry, rz))
    Rx = np.array([[1, 0, 0], [0, math.cos(ax), -math.sin(ax)], [0, math.sin(ax), math.cos(ax)]])
    Ry = np.array([[math.cos(ay), 0, math.sin(ay)], [0, 1, 0], [-math.sin(ay), 0, math.cos(ay)]])
    Rz = np.array([[math.cos(az), -math.sin(az), 0], [math.sin(az), math.cos(az), 0], [0, 0, 1]])
    R = Rx @ Ry @ Rz * s
    a, b = R[:, 0], R[:, 1]
    o = -a * w / 2 - b * h / 2
    world = np.stack([a, b, o], 1)
    lens = np.array([[LENS, 0, cx], [0, LENS, cy], [0, 0, 1.0]])
    return lens @ (world + np.array([[0, 0, 0], [0, 0, 0], [0, 0, LENS]]))


def corners(m, x, y, w, h):
    p = m @ np.array([[x, x + w, x + w, x], [y, y, y + h, y + h], [1, 1, 1, 1]])
    return (p[:2] / p[2]).T


def flat(cx, cy, w, h, turn=0.0):
    a = math.radians(turn); u = np.array([math.cos(a), math.sin(a)]) * w / 2; v = np.array([-math.sin(a), math.cos(a)]) * h / 2
    o = np.array([cx, cy])
    return np.array([o - u - v, o + u - v, o + u + v, o - u + v])


def sk(m):
    return skia.Matrix.MakeAll(*(m / m[2, 2]).flatten().tolist())


def onto(w, h, quad):
    """The matrix that lays a w by h picture on four points of the screen."""
    m = skia.Matrix()
    m.setPolyToPoly([skia.Point(0, 0), skia.Point(w, 0), skia.Point(w, h), skia.Point(0, h)], [skia.Point(*map(float, q)) for q in quad])
    return m


@functools.cache
def shadow(w, h):
    s = skia.Surface((w + 400) // 4, (h + 400) // 4)
    s.getCanvas().drawRoundRect(skia.Rect.MakeXYWH(50, 50, w / 4, h / 4), 5, 5,
                                skia.Paint(Color=0xE0000000, MaskFilter=skia.MaskFilter.MakeBlur(skia.kNormal_BlurStyle, 17), AntiAlias=True))
    return s.makeImageSnapshot()


def cast(c, w, h, alpha=1.0):
    c.drawImageRect(shadow(int(w), int(h)), skia.Rect.MakeXYWH(-200, -160, w + 400, h + 400), SMOOTH, skia.Paint(Alphaf=alpha))


# ---- the window ---------------------------------------------------------------------------------

LIB = dict(cx=1290, cy=540, s=1.02, ry=-8, rx=1)
HOME = dict(cx=712, cy=540, s=.98, ry=8, rx=1)
HERO = dict(cx=1335, cy=700, s=1.6)
FULL = dict(cx=960, cy=540, s=W / WIN_W)
PLAY = dict(cx=1345, cy=540, s=1.10, ry=-6, rx=1)
MID = dict(cx=960, cy=540, s=1.16)
BACK = dict(cx=960, cy=540, s=.98)
THREE = dict(cx=960, cy=565, s=.72)
MOVES = [  # start, end, where to, how
    (T.LIBRARY - .75, T.LIBRARY + .05, LIB, out_cubic), (T.LIBRARY + .1, T.HOME - .4, {**LIB, "s": 1.05, "ry": -5}, soft),
    (T.HOME - .15, T.HOME + .75, HOME, in_out), (T.HOME + .8, T.HOME + 2.1, {**HOME, "s": 1.0, "ry": 6}, soft),
    (T.HOME + 2.1, T.HOME + 3.2, HERO, in_out), (T.PLAYER - .42, T.PLAYER + .05, FULL, in_out),
    (T.PLAYER + 2.05, T.PLAYER + 2.85, PLAY, in_out), (T.PLAYER + 2.9, T.SERIES - .45, {**PLAY, "s": 1.13, "ry": -4}, soft),
    (T.SERIES - .4, T.SERIES + .4, MID, in_out), (T.SERIES + 1.15, T.SERIES + 1.9, BACK, in_out),
    (T.TOGETHER - .35, T.TOGETHER + .35, MID, in_out), (T.TOGETHER + .6, T.TOGETHER + 1.35, BACK, in_out),
    (T.TOGETHER + 3.9, T.TOGETHER + 4.7, THREE, in_out),
]
REST = dict(cx=960.0, cy=540.0, s=1.0, rx=0.0, ry=0.0, rz=0.0)


def pose(t):
    now = {**REST, **LIB, "cy": 1750, "rx": 24}
    for a, b, to, ease in MOVES:
        p = seg(t, a, b, ease)
        if p <= 0: break
        now = {k: lerp(now[k], {**REST, **to}[k], p) for k in now}
    return now


def dim(t):
    """How far the window has gone from behind the card lifted out of it."""
    return max(seg(t, T.SERIES + 1.2, T.SERIES + 1.8) * (1 - seg(t, T.TOGETHER - .3, T.TOGETHER + .1)),
                     seg(t, T.TOGETHER + .65, T.TOGETHER + 1.3) * (1 - seg(t, T.TOGETHER + 3.9, T.TOGETHER + 4.5)))


def wheel(t, notches, step=250):
    """Scrolling the way the app does it: each notch adds to one target and the page glides there."""
    return sum(step * seg(t, at, at + .42, out_cubic) for at in notches)


LIB_WHEEL = [T.SCROLL + i * T.BEAT for i in range(4)]
SERIES_WHEEL = [T.SERIES + .85, T.SERIES + 1.0, T.SERIES + 1.15]
SERIES_DEEP = 780
EPISODES = (80, 990, 790, 600)      # the piece of the series page that is lifted out: episodes 3 to 7
PANEL = (765.5, 65.5, 605, 519)
MENU = (900, 350, 330, 345)
TOAST = (600, 70, 240, 48)


def sheet(c, img, alpha=1.0, src=None, dst=None):
    src = skia.Rect.MakeWH(img.width(), img.height()) if src is None else skia.Rect.MakeXYWH(*(v * 2 for v in src))
    dst = skia.Rect.MakeWH(WIN_W, WIN_H) if dst is None else skia.Rect.MakeXYWH(*dst)
    c.drawImageRect(img, src, dst, SMOOTH, skia.Paint(Alphaf=alpha))


def scrolled(c, img, top, by, alpha=1.0):
    """A tall capture scrolled inside the window; the rail and the bottom edge come from the plain one."""
    sheet(c, top, alpha)
    if by <= 0: return
    c.save(); c.clipRect(skia.Rect.MakeLTRB(RAIL, 0, WIN_W, FOLD))
    sheet(c, img, alpha, (RAIL, by, WIN_W - RAIL, FOLD), (RAIL, 0, WIN_W - RAIL, FOLD))
    c.restore()


def playing(ft):
    """The second of the film on screen: the episode resumes at 5:17 and never stops."""
    return 317 + (ft - T.PLAYER) if ft < T.TOGETHER - 3 else 326 + (ft - T.TOGETHER)


def player(c, t, ft, alpha=1.0, controls=1.0, menus=True):
    c.saveLayerAlpha(skia.Rect.MakeWH(WIN_W, WIN_H), round(255 * (alpha))) if alpha < 1 else c.save()
    c.drawRect(skia.Rect.MakeWH(WIN_W, WIN_H), skia.Paint(Color=0xFF000000))
    sec, img = playing(ft), film_frame(playing(ft))
    h = WIN_W * img.height() / img.width()
    c.drawImageRect(img, skia.Rect.MakeXYWH(0, (WIN_H - h) / 2, WIN_W, h), SMOOTH)
    if controls > 0:
        sheet(c, chrome(max(317, min(int(sec), 332))), controls)
        if menus and t < T.SERIES + 1:
            shown = seg(t, T.TRACKS_CLICK + .03, T.TRACKS_CLICK + .18) * (1 - seg(t, T.TRACK_PICK + 1.2, T.TRACK_PICK + 1.35))
            picked = seg(t, T.TRACK_PICK + .02, T.TRACK_PICK + .1)
            if shown > 0:
                sheet(c, chrome("subs"), shown * (1 - picked), MENU, MENU)
                sheet(c, chrome("pick"), shown * picked, MENU, MENU)
            toast = picked * (1 - seg(t, T.TRACK_PICK + 2.2, T.TRACK_PICK + 2.5))
            if toast > 0: sheet(c, chrome("pick"), toast, TOAST, TOAST)
    c.restore()


def card(c, img, rect, home, away, p, alpha=1.0, radius=16):
    """A piece of the window lifted out of it: from where it sits to where it can be read."""
    x, y, w, h = rect
    quad = corners(home, x, y, w, h) * (1 - p) + corners(away, 0, 0, w, h) * p
    c.save(); c.concat(onto(w, h, quad))
    cast(c, w, h, p * alpha)
    c.clipRRect(skia.RRect.MakeRectXY(skia.Rect.MakeWH(w, h), radius, radius), True)
    sheet(c, img, alpha, rect, (0, 0, w, h))
    return quad     # the caller draws on it, then restores


def watched(t): return 3 + sum(t >= at for at in T.CUBES)


def in_window(c, t, ft):
    """What the app shows now, in its own pixels."""
    if t < T.HOME + .2:
        scrolled(c, shot("library-tall"), shot("library"), wheel(t, LIB_WHEEL))
        for i, (x, y, w, h) in tiles().items():     # the tiles whose poster is still in the air
            if y < FOLD and t < landing(i):
                c.drawRect(skia.Rect.MakeXYWH(x - 1, y - 1, w + 2, min(h, FOLD - y) + 2), skia.Paint(Color=0xFF0C0D10))
    if T.HOME_CLICK < t < T.PLAYER + .1:
        sheet(c, shot("home"), seg(t, T.HOME_CLICK + .03, T.HOME_CLICK + .2))
    if T.CONTINUE_CLICK < t < T.SERIES + .2:
        player(c, t, ft, seg(t, T.CONTINUE_CLICK + .04, T.CONTINUE_CLICK + .22), seg(t, T.CONTINUE_CLICK + .35, T.CONTINUE_CLICK + .6))
    if T.SERIES - .06 < t < T.TOGETHER + .1:
        n = watched(t)
        by = min(wheel(t, SERIES_WHEEL, 260), SERIES_DEEP)
        scrolled(c, shot(f"series-tall-{n}"), shot(f"series-{n}"), by, seg(t, T.SERIES - .05, T.SERIES + .12))
    if T.TOGETHER - .1 < t:
        player(c, t, ft, seg(t, T.TOGETHER - .08, T.TOGETHER + .08), menus=False)


def people(t): return 1 + sum(t >= at for at in T.JOIN)


def panel_part(c, t):
    """The room panel: who is in it now fades over who was."""
    n = people(t)
    if n > 1:
        sheet(c, shot(f"room-{n}"), seg(t, T.JOIN[n - 2], T.JOIN[n - 2] + .15), PANEL, (0, 0, PANEL[2], PANEL[3]))
    for i, at in enumerate(T.JOIN):
        g = seg(t, at, at + .08) * (1 - seg(t, at + .1, at + .9))
        if g > 0:                   # the row of whoever just arrived, for a moment
            c.drawRoundRect(skia.Rect.MakeXYWH(290 - 8, 192 + i * 44 - 21, 302, 42), 10, 10, skia.Paint(Color4f=skia.Color4f(.60, .86, .60, .26 * g), AntiAlias=True))


# The pointer: when it is where, in the window's own pixels
PATH = [(T.HOME - 1.6, 900, 560), (T.HOME_CLICK - .12, 34, 102), (T.HOME + .5, 60, 130), (T.HOME + 1.4, 520, 520), (T.HOME + 1.9, 520, 520), (T.CONTINUE_CLICK - .15, 200, 332),
        (T.PLAYER + .4, 330, 420), (T.PLAYER + 1.9, 330, 420), (T.TRACKS_CLICK - .12, 1062, 772), (T.TRACKS_CLICK + .3, 1062, 772), (T.TRACK_PICK - .2, 1052, 522), (T.SERIES - .6, 1092, 560)]


def pointer(c, t):
    a = seg(t, PATH[0][0], PATH[0][0] + .3) * (1 - seg(t, T.PLAYER + .1, T.PLAYER + .4)) if t < T.PLAYER + 1 else \
        seg(t, T.PLAYER + 1.9, T.PLAYER + 2.2) * (1 - seg(t, T.SERIES - .9, T.SERIES - .6))
    if a <= 0: return
    x, y = PATH[0][1:]
    for (t0, x0, y0), (t1, x1, y1) in zip(PATH, PATH[1:]):
        if t >= t0:
            p = seg(t, t0, t1, in_out)
            bow = math.sin(p * math.pi) * .06
            x, y = lerp(x0, x1, p) + (y1 - y0) * bow, lerp(y0, y1, p) - (x1 - x0) * bow
    press = max((1 - abs(clamp((t - at + .1) / .2) * 2 - 1)) for at in T.CLICKS)
    for at in T.CLICKS:
        p = seg(t, at, at + .5, out_cubic)
        if 0 < p < 1:
            c.drawCircle(x, y, 8 + 34 * p, skia.Paint(Color4f=skia.Color4f(.99, .79, .0, .9 * (1 - p)), Style=skia.Paint.kStroke_Style, StrokeWidth=3.5 * (1 - p) + .5, AntiAlias=True))
    c.save(); c.translate(x, y); k = 1.35 * (1 - .14 * press); c.scale(k, k)
    arrow = skia.Path(); arrow.addPoly([skia.Point(*q) for q in ((0, 0), (0, 17), (4.1, 13.2), (6.9, 19.6), (9.7, 18.4), (6.9, 12.2), (12.4, 12.2))], True)
    c.drawPath(arrow, skia.Paint(Color=0xFF000000, Alphaf=a, Style=skia.Paint.kStroke_Style, StrokeWidth=2.6, StrokeJoin=skia.Paint.kRound_Join, AntiAlias=True))
    c.drawPath(arrow, skia.Paint(Color=0xFFFFFFFF, Alphaf=a, AntiAlias=True))
    c.restore()


def window(c, t, ft):
    if t < T.LIBRARY - .8: return
    m = hold(**pose(t))
    if t > T.TOGETHER + 4:                      # the two friends' windows, on the same frame of the film
        for i, (side, who) in enumerate(((-1, "Sam"), (1, "Kai"))):
            p = seg(t, T.TOGETHER + 3.95 + i * .1, T.TOGETHER + 4.75 + i * .1, out_cubic)
            if p <= 0: continue
            c.save(); c.concat(sk(hold(cx=960 + side * lerp(1900, 700, p), cy=575, s=.57, ry=-side * 22)))
            cast(c, WIN_W, WIN_H)
            c.clipRRect(skia.RRect.MakeRectXY(skia.Rect.MakeWH(WIN_W, WIN_H), 14, 14), True)
            player(c, t, ft, menus=False)
            c.restore()
    d = dim(t)
    c.save() if d <= 0 else c.saveLayerAlpha(None, round(255 * (1 - d)))
    c.concat(sk(m))
    full = seg(t, T.PLAYER - .2, T.PLAYER) * (1 - seg(t, T.PLAYER + 2.05, T.PLAYER + 2.3))
    cast(c, WIN_W, WIN_H, 1 - full)
    r = 14 * (1 - full)
    c.clipRRect(skia.RRect.MakeRectXY(skia.Rect.MakeWH(WIN_W, WIN_H), r, r), True)
    in_window(c, t, ft)
    pointer(c, t)
    c.restore()

    if T.SERIES + 1.2 < t < T.TOGETHER + .1:    # the episodes
        p = seg(t, T.SERIES + 1.25, T.SERIES + 1.95, in_out)
        drift = seg(t, T.SERIES + 1.95, T.TOGETHER)
        gone = seg(t, T.TOGETHER - .4, T.TOGETHER, in_cubic)
        x, y, w, h = EPISODES
        by = min(wheel(t, SERIES_WHEEL, 260), SERIES_DEEP)
        away = hold(cx=lerp(640, 652, drift), cy=540 - gone * 1200, s=1.40, ry=lerp(9, 5, drift), rx=1, w=w, h=h)
        home = m @ np.array([[1, 0, 0], [0, 1, -by], [0, 0, 1.0]])
        n = watched(t)
        card(c, shot(f"series-tall-{n}"), EPISODES, home, away, p)
        for i, at in enumerate(T.CUBES):        # each tick lands with a small ring of its own
            q = seg(t, at, at + .6, out_cubic)
            if 0 < q < 1:
                cy = 1169 + i * 118 - y
                c.drawRoundRect(skia.Rect.MakeXYWH(96 - x, cy - 51, 758, 102), 12, 12, skia.Paint(Color4f=skia.Color4f(.60, .86, .60, .20 * (1 - q)), AntiAlias=True))
                c.drawCircle(118 - x, cy, 8 + 26 * q, skia.Paint(Color4f=skia.Color4f(.60, .86, .60, 1 - q), Style=skia.Paint.kStroke_Style, StrokeWidth=3, AntiAlias=True))
        c.restore()
    if T.TOGETHER - .1 < t:                     # the room
        p = seg(t, T.TOGETHER + .6, T.TOGETHER + 1.35, in_out) * (1 - seg(t, T.TOGETHER + 3.85, T.TOGETHER + 4.65, in_out))
        drift = seg(t, T.TOGETHER + 1.35, T.TOGETHER + 3.9)
        away = hold(cx=1345, cy=540, s=1.60, ry=lerp(-9, -5, drift), rx=1, w=PANEL[2], h=PANEL[3])
        card(c, shot(f"room-{max(1, people(t) - 1)}"), PANEL, m, away, p, seg(t, T.TOGETHER - .08, T.TOGETHER + .08), 20)
        panel_part(c, t)
        c.restore()


# ---- the files, and what is in them -------------------------------------------------------------

COLS, ROWS, COL_W, ROW_H = 5, 27, 940, 74


@functools.cache
def names():
    """The wall of file names: where each one is, what it says, and the show it turns out to be."""
    rng = np.random.default_rng(11)
    spots = sorted(((c, r) for c in range(COLS) for r in range(ROWS)), key=lambda q: math.hypot((q[0] - 2) * COL_W * .8, (q[1] - 13) * ROW_H * 1.7))
    order = [1] + [i for i in rng.permutation(len(SHOWS)) if i != 1]        # Light in the Darkness opens
    # The shows sit evenly over the middle of the wall, one name each; other episodes fill the rest
    chosen = {spots[0]: 1}
    inner = [q for q in spots[1:] if (q[0] + q[1]) % 2 == 1 and .4 < q[0] < 3.6 or q[0] in (1, 3) and q[1] % 3 == 0]
    for i, q in zip(order[1:], inner): chosen[q] = i
    out = []
    for q in spots:
        i = chosen.get(q)
        show = SHOWS[i if i is not None else int(rng.integers(len(SHOWS)))]
        name = file_name(show, int(rng.integers(1, max(2, show["disk"] + 1))) if i != 1 else 3)
        forms = [show["title"].replace("'", "")]
        forms += [forms[0].replace(" ", "."), forms[0].lower().replace(" ", "_")]
        title = next(f for f in forms if f in name)
        at = name.index(title)
        out.append(dict(show=i, parts=(name[:at], title, name[at + len(title):]),
                        x=(q[0] - 2) * COL_W + (q[1] % 3 - 1) * 60, y=(q[1] - 13) * ROW_H, dist=math.hypot((q[0] - 2) * COL_W, (q[1] - 13) * ROW_H * 1.6)))
    return out


def files_zoom(t): return 2.05 * math.exp(-1.0 * soft(clamp(t / 4.0)) - .05 * t)


def turning(rank): return T.GATHER + .12 + rank * .040


@functools.cache
def flock():
    """The shows in the order they are found, each with its place in the four rows that frame the words."""
    found = [n for n in names() if n["show"] is not None]
    rows = [[], [], [], []]
    for n in sorted(found, key=lambda n: n["y"]):
        rows[min(3, sum(len(r) for r in rows) // 11)].append(n)
    slots = {}
    for r, row in enumerate(rows):
        for k, n in enumerate(sorted(row, key=lambda n: n["x"])): slots[n["show"]] = (r, k)
    return [(rank, n, slots[n["show"]]) for rank, n in enumerate(found)]


@functools.cache
def landings():
    order = sorted((i for i in range(len(SHOWS)) if i in tiles()), key=lambda i: (tiles()[i][1], tiles()[i][0]))
    return {i: T.LIBRARY - .2 + k * .022 for k, i in enumerate(order)}


def landing(i): return landings().get(i, T.LIBRARY)


def files(c, t):
    if t > T.LIBRARY + 1.6: return
    z = files_zoom(t)
    leave = seg(t, T.GATHER + .3, T.GATHER + 1.7)
    drift = -t * 14
    found = {n["show"]: rank for rank, n, _ in flock()}
    for n in names():
        x, y = W / 2 + n["x"] * z, H / 2 + (n["y"] + drift) * z
        if not (-900 * z < x - W / 2 + 960 and -60 < y < H + 60 and -500 < x < W + 500): continue
        come = seg(t, .25 + n["dist"] / 700, .55 + n["dist"] / 700) if n["dist"] > 0 else 1.0
        size = 36 * z
        pre, title, post = n["parts"]
        w = [width(p, size, MONO) for p in (pre, title, post)]
        left = x - sum(w) / 2
        if n["show"] is None:
            a = come * (1 - leave) * .42
            text(c, pre + title + post, left, y, size, INK, MONO, a)
            continue
        g = turning(found[n["show"]])
        lit, off = seg(t, g, g + .2), seg(t, g + .32, g + .55)
        base = come * lerp(.42 if n["dist"] > 0 else .95, 1, lit)
        text(c, pre, left, y, size, INK, MONO, come * .42 * (1 - lit) if n["dist"] > 0 else .95 * (1 - lit * .8) * (1 - off))
        text(c, title, left + w[0], y, size, skia.Color4f(lerp(.945, .992, lit), lerp(.953, .788, lit), lerp(.969, .004, lit), 1).toColor(), MONO, base * (1 - off))
        text(c, post, left + w[0] + w[1], y, size, INK, MONO, come * .42 * (1 - lit) if n["dist"] > 0 else .95 * (1 - lit * .8) * (1 - off))


def flight(c, t):
    """Each poster: out of its file name, into the rows around the words, and down into the Library."""
    if not T.GATHER < t < T.LIBRARY + 1.7: return
    m = hold(**pose(t))
    for rank, n, (r, k) in flock():
        i, g = n["show"], turning(rank) + .28
        p = seg(t, g, g + .8, in_out)
        if t < g: continue
        z = files_zoom(min(t, g)); pre, title, post = n["parts"]
        a = flat(W / 2 + n["x"] * z, H / 2 + (n["y"] - g * 14) * z - 10 * z, 40, 60)
        slide = (t - 6) * (26 if r % 2 else -26)
        ph = 252
        cy = (62, 62 + ph + 16, H - 62 - ph - 16, H - 62)[r]
        b = flat(W / 2 + (k - 5) * (ph * 2 / 3 + 16) + slide, cy, ph * 2 / 3, ph)
        quad = a * (1 - p) + b * p
        grow = seg(t, g, g + .22)
        alpha, land = grow, landing(i)
        q = seg(t, land - .75, land, in_out)
        if q > 0:
            if i in tiles():
                x, y, w, h = tiles()[i]
                quad = quad * (1 - q) + corners(m, x, y, w, h) * q
                if y > 700: alpha *= 1 - seg(q, .55, .95)
                if t >= land and y < 700: continue
            else:
                quad = quad + np.array([0, -900 if r < 2 else 900]) * in_cubic(q); alpha *= 1 - q
        if alpha <= 0: continue
        swap = seg(q, .55, 1) if i in tiles() else 0
        img = poster(SHOWS[i]["key"])
        c.save(); c.concat(onto(img.width(), img.height(), quad))
        c.drawImage(img, 0, 0, SMOOTH, skia.Paint(Alphaf=alpha))
        if swap > 0: c.drawImageRect(tile(i), skia.Rect.MakeWH(img.width(), img.height()), SMOOTH, skia.Paint(Alphaf=alpha * swap))
        c.restore()


# ---- themes -------------------------------------------------------------------------------------

STEMS = sorted(p.stem for p in (repo / "apps/desktop/themes").glob("*.yaml"))
TRY = ["everforest-light-medium", "tokyo-night-storm", "gruvbox-light-soft", "solarized-dark"]


@functools.cache
def theme(stem):
    """Its name, the page's own colour, and whether that is a light one."""
    name = next(l.split('"')[1] for l in (repo / f"apps/desktop/themes/{stem}.yaml").read_text().splitlines() if l.startswith("name:"))
    px = image.__wrapped__(cap / f"theme-{stem}.png").toarray(colorType=skia.kRGBA_8888_ColorType)[1580, 2000]
    return name, tuple(int(v) for v in px[:3]), int(px[:3].sum()) > 380


def themes(c, t):
    k = min(int((t - T.THEMES) / T.THEME_STEP), 3)
    out = seg(t, T.THEMES + 4, T.THEMES + 5.1, in_out)

    def one(stem, since):
        name, bg, light = theme(stem)
        f = .93 if light else 1.0
        c.drawRect(skia.Rect.MakeWH(W, H), skia.Paint(Color=skia.Color(*(int(v * f) for v in bg))))
        kick = 1 - seg(t, since, since + .5, out_cubic)
        slide = seg(t, T.THEMES, T.THEMES + 4)
        m = dict(cx=lerp(1290, 1300, slide), cy=540, s=1.02 + .03 * kick, ry=lerp(-9, -4, slide), rx=1)
        c.save(); c.concat(sk(hold(**m))); cast(c, WIN_W, WIN_H, .35 if light else .9)
        c.clipRRect(skia.RRect.MakeRectXY(skia.Rect.MakeWH(WIN_W, WIN_H), 14, 14), True)
        sheet(c, shot(f"theme-{stem}")); c.restore()
        first, _, rest = name.partition(" ")
        rest = rest.split(" ") if rest else []
        caption(c, t, since - .1, T.THEMES + 3.6 if stem == TRY[3] else since + 9, [first, *rest], 76, 540, 98, 0xFF14161B if light else INK)

    if out <= 0:
        if k: one(TRY[k - 1], T.THEMES + (k - 1) * T.THEME_STEP)
        c.save()
        if k:
            edge = lerp(-300, W + 300, seg(t, T.THEMES + k * T.THEME_STEP, T.THEMES + k * T.THEME_STEP + .42, in_out))
            wipe = skia.Path(); wipe.addPoly([skia.Point(-400, 0), skia.Point(edge + 140, 0), skia.Point(edge - 140, H), skia.Point(-400, H)], True)
            c.clipPath(wipe, True)
        one(TRY[k], T.THEMES + k * T.THEME_STEP)
        c.restore()
        return
    # Out to all of them, the last one tried in the middle
    bg = theme(TRY[3])[1]
    c.drawRect(skia.Rect.MakeWH(W, H), skia.Paint(Color=skia.Color(*bg)))
    c.drawRect(skia.Rect.MakeWH(W, H), skia.Paint(Color=GROUND, Alphaf=out))
    rest = [s for s in STEMS if s != TRY[3]]
    cells = rest[:17] + [TRY[3]] + rest[17:]
    late = seg(t, T.THEMES + 5.1, T.WORDS)
    leave = seg(t, T.WORDS - .35, T.WORDS, in_cubic)
    s = math.exp(lerp(math.log(1.02), math.log(.1735), out)) * (1 + .03 * late + 1.5 * leave)
    m = hold(cx=lerp(1300, 960, out), cy=lerp(540, 634, out), s=s, ry=lerp(-4, 0, out), rx=lerp(1, 7 * (1 - late * .5), out))
    c.save(); c.concat(sk(m))
    for i, stem in enumerate(cells):
        x, y = (i % 7 - 3) * 1530, (i // 7 - 2) * 900
        r = skia.Rect.MakeXYWH(x, y, WIN_W, WIN_H)
        c.save(); c.clipRRect(skia.RRect.MakeRectXY(r, lerp(14, 44, out), lerp(14, 44, out)), True)
        c.drawImageRect(shot(f"theme-{stem}") if stem == TRY[3] and out < .8 else small_theme(stem), r, SMOOTH,
                        skia.Paint(Alphaf=1 if stem == TRY[3] else seg(t, T.THEMES + 4, T.THEMES + 4.4)))
        c.restore()
    c.restore()
    if leave > 0: c.drawRect(skia.Rect.MakeWH(W, H), skia.Paint(Color=GROUND, Alphaf=leave))
    caption(c, t, T.THEMES + 4.75, T.WORDS - .4, ["35 themes"], W / 2, 118, 150, align=.5)


# ---- the words, the end, the credits ------------------------------------------------------------

WORDS = ["Free", "No server", "No account", "No telemetry", "Open source"]


def wall(c, t, alpha):
    """All the artwork as one floor that runs away under the words, a jump further on every beat."""
    if alpha <= 0: return
    beats = (t - T.WORDS) / T.WORD_STEP
    run = (math.floor(beats) + seg(beats % 1, 0, .55, out_cubic)) * 330 + (t - T.WORDS) * 60
    m = hold(cx=W / 2, cy=H / 2, s=1.0, rx=30, rz=-14, w=0, h=0)
    keys = [s["key"] for s in SHOWS]
    c.save(); c.concat(sk(m))
    for col in range(-6, 6):
        off = run * (1 if col % 2 else -1) + col * 137
        first = math.floor((-1150 - off) / 372)
        for row in range(first, first + 8):
            y = row * 372 + off
            c.drawImageRect(poster(keys[(row + col * 9) % len(keys)]), skia.Rect.MakeXYWH(col * 252 + 12, y, 232, 348), SMOOTH, skia.Paint(Alphaf=alpha))
    c.restore()


def words(c, t):
    into, out = seg(t, T.WORDS, T.WORDS + .3), seg(t, T.END - .3, T.END, in_cubic)
    wall(c, t, .34 * into * (1 - out))
    k = min(int((t - T.WORDS) / T.WORD_STEP), 4)
    at = T.WORDS + k * T.WORD_STEP
    p = seg(t, at, at + .5, out_expo)
    end = seg(t, T.END - .3, T.END - .02, in_cubic)
    size = 330
    c.save(); c.translate(W / 2, H / 2); z = lerp(1.22, 1, p) * (1 + .02 * (t - at)) * (1 - .1 * end); c.scale(z, z)
    text(c, WORDS[k], 0, size * .345, size, INK, DISPLAY, (1 if k else into) * (1 - end), .5)
    c.restore()


def mark(c, cx, cy, size, strike):
    """The app's mark: the plate lands first, then its character is drawn down onto it."""
    c.save(); c.translate(cx - size / 2, cy - size / 2); c.scale(size / 1024, size / 1024)
    c.drawRoundRect(skia.Rect.MakeXYWH(14, 14, 996, 996), 225, 225, skia.Paint(Color=YELLOW, AntiAlias=True))
    c.clipRect(skia.Rect.MakeLTRB(0, 0, 1024, 1024 * strike))
    c.drawImageRect(image(repo / "assets/logo/logo.png"), skia.Rect.MakeWH(1024, 1024), SMOOTH)
    c.restore()


def end(c, t):
    p = seg(t, T.END, T.END + .7, out_expo)
    out = seg(t, T.CREDITS - .45, T.CREDITS - .05, in_cubic)
    ambient(c, "winter-fairies", t, seg(t, T.END, T.END + 1.5) * (1 - out), .20)
    c.save(); c.translate(0, -70 * out)
    size = 250 * lerp(1.5, 1, p) * (1 - .15 * out)
    if out < 1:
        c.saveLayerAlpha(None, round(255 * (seg(t, T.END, T.END + .1) * (1 - out))))
        mark(c, W / 2, 318, size, seg(t, T.END + .1, T.END + .7, in_out))
        c.restore()
    caption(c, t, T.END + .85, T.CREDITS - .45, ["Your anime. Your computer."], W / 2, 590, 168, align=.5)
    a = seg(t, T.END + 1.9, T.END + 2.4) * (1 - out)
    text(c, "anibeam.app", W / 2, 792, 62, YELLOW, STRONG, a, .5)
    text(c, "Linux, Windows, Mac, Android", W / 2, 872, 36, SOFT, TEXT, seg(t, T.END + 2.2, T.END + 2.7) * (1 - out), .5)
    c.restore()


@functools.cache
def credit_blocks():
    """Every work in the film under the person who made it, from the website's own credits."""
    by = json.loads((posters / "credits.json").read_text())["artists"]
    used = {s["key"] for s in SHOWS}
    groups = {}
    for key in sorted(used):
        e = by[key]
        work = e["work"]
        where = "Pepper&Carrot" if "Pepper&Carrot" in work else "Morevna" if "Morevna Project" in work else "Sintel" if work.startswith("Sintel") else "Spring"
        title = work.replace(" (Pepper&Carrot)", "").replace(" (Morevna Project)", "").replace(" (concept art)", "").replace("Sintel, ", "").replace(" (Spring concept art)", "")
        groups.setdefault(where, []).append((title, e["by"], e["license"]))
    assert sum(map(len, groups.values())) == len(SHOWS)
    lic = {k: {l for _, _, l in v} for k, v in groups.items()}
    assert lic == {"Pepper&Carrot": {"CC BY 4.0"}, "Morevna": {"CC BY 4.0"}, "Sintel": {"CC BY 3.0"}, "Spring": {"CC BY 4.0"}}, lic
    say = lambda k: ", ".join(sorted({t for t, _, _ in groups[k]}))
    left = [("Pepper&Carrot artwork", "David Revoy, peppercarrot.com, CC BY 4.0", say("Pepper&Carrot")),
            ("Typefaces", "Archivo and B612, SIL Open Font License", ""),
            ("Music and sound", "Synthesised for this film, no samples", "")]
    right = [("Sintel, the film", "\u00a9 Blender Foundation, durian.blender.org, CC BY 3.0", ""),
             ("Sintel concept art", "David Revoy / Blender Foundation, CC BY 3.0", say("Sintel")),
             ("Spring concept art", "David Revoy / Blender Foundation, CC BY 4.0", say("Spring")),
             ("Morevna Project artwork", "Anastasia Majzhegisheva, morevnaproject.org, CC BY 4.0", say("Morevna"))]
    return left, right


def wrap(s, size, room, style):
    lines, now = [], ""
    for word in s.split(" "):
        if now and width(f"{now} {word}", size, style) > room: lines.append(now); now = word
        else: now = f"{now} {word}".strip()
    return lines + [now] if now else lines


def credits(c, t):
    a = seg(t, T.CREDITS, T.CREDITS + .5) * (1 - seg(t, T.LENGTH - .9, T.LENGTH - .1))
    for x, room, blocks in zip((110, 1030), (780, 780), credit_blocks()):
        y = 130
        for head, who, works in blocks:
            text(c, head, x, y, 52, INK, DISPLAY, a); y += 42
            text(c, who, x, y, 26, YELLOW, TEXT, a); y += 38
            for line in wrap(works, 26, room, TEXT):
                text(c, line, x, y, 26, 0xFFC2C7D1, TEXT, a); y += 37
            y += 40
    text(c, "Shows and episodes are made up. Artwork cropped, film shortened.", 110, H - 62, 26, SOFT, TEXT, a)
    text(c, "creativecommons.org/licenses/by/3.0 and /by/4.0", W - 110, H - 62, 26, SOFT, TEXT, a, 1)


# ---- a frame ------------------------------------------------------------------------------------

def draw(c, t, ft):
    c.clear(GROUND)
    if t >= T.CREDITS: return credits(c, t)
    if t >= T.END: return end(c, t)
    if t >= T.WORDS: return words(c, t)
    if t >= T.THEMES: return themes(c, t)
    if t > T.GATHER: ambient(c, "a-dreamers-lake", t, seg(t, T.GATHER + 1, T.LIBRARY) * (1 - seg(t, T.HOME, T.HOME + .8)))
    if t > T.HOME: ambient(c, "sintel-s4", t, seg(t, T.HOME, T.HOME + .8) * (1 - seg(t, T.PLAYER - .3, T.PLAYER)), .34)
    if t > T.PLAYER + 1:        # lit by the film while it is on screen, steady when only its card is
        steady = max(seg(t, T.SERIES - .2, T.SERIES + .6) * (1 - seg(t, T.TOGETHER - .3, T.TOGETHER + .3)),
                     seg(t, T.TOGETHER + .6, T.TOGETHER + 1.3) * (1 - seg(t, T.TOGETHER + 3.8, T.TOGETHER + 4.5)))
        if steady < 1: ambient(c, int((playing(ft) - FILM_FROM) * FILM_FPS), t)
        ambient(c, "sintel-s4", t, steady)
    files(c, t)
    window(c, t, ft)
    flight(c, t)
    caption(c, t, T.GATHER + 1.35, T.LIBRARY - .85, ["Finds the show in every file"], W / 2, H / 2, 168, align=.5)
    caption(c, t, T.LIBRARY + .45, T.HOME - .5, ["Every show", "you own,", "in one place."], 76, H / 2, 104)
    caption(c, t, T.HOME + .3, T.HOME + 2.05, ["Remembers", "where you", "stopped"], 1470, H / 2, 92)
    caption(c, t, T.PLAYER + 2.6, T.SERIES - .5, ["Plays every", "track you", "have"], 76, H / 2, 104)
    caption(c, t, T.SERIES + 1.6, T.TOGETHER - .4, ["Updates", "AniList and", "MyAnimeList"], 1300, H / 2, 122)
    caption(c, t, T.TOGETHER + 1.1, T.TOGETHER + 3.8, ["Watch", "together"], 110, H / 2, 190)
    if t > T.TOGETHER + 4.3:
        for x, who in ((225, "Sam"), (960, "Alex"), (1695, "Kai")):
            text(c, who, x, 240 if who == "Alex" else 312, 56, INK, DISPLAY, seg(t, T.TOGETHER + 4.6, T.TOGETHER + 5), .5)


# When things move fast enough to need many moments per frame
FAST = [(T.LIBRARY - .9, T.LIBRARY + 1.3), (T.SCROLL, T.SCROLL + 2), (T.HOME - .5, T.HOME + .8), (T.HOME + 2.1, T.HOME + 3.2), (T.PLAYER - .45, T.PLAYER + .1),
        (T.PLAYER + 2, T.PLAYER + 2.9), (T.SERIES - .5, T.SERIES + 2), (T.TOGETHER - .45, T.TOGETHER + 1.4), (T.TOGETHER + 3.8, T.TOGETHER + 4.9),
        (T.THEMES + 3.9, T.THEMES + 5.2), (T.WORDS - .4, T.WORDS), (T.END - .3, T.END + .8)]
FAST += [(T.THEMES + i, T.THEMES + i + .5) for i in range(4)] + [(T.WORDS + i, T.WORDS + i + .6) for i in range(5)]

WIPES = [T.THEMES + i * T.THEME_STEP for i in (1, 2, 3)] + [T.THEMES + 4.3]


@functools.cache
def canvas():
    px = np.zeros((H, W, 4), np.uint8)
    return px, skia.Surface(px, colorType=skia.kRGBA_8888_ColorType)


@functools.cache
def sums(): return np.zeros((H, W, 4), np.uint16), np.zeros((H, W, 4), np.float32)


@functools.cache
def grain():
    """A breath of noise, so the dark blurred grounds never show steps."""
    return np.random.default_rng(3).normal(.5, 1.25, (H + 64, W + 64, 1)).astype(np.float32)


def frame(n):
    t = n / FPS
    px, surface = canvas()
    k = 18 if any(a <= t < a + .5 for a in WIPES) else 10 if any(a <= t < b for a, b in FAST) else 1 if t >= T.CREDITS + .6 and t < T.LENGTH - 1 else 3
    total, light = sums()
    total[:] = 0
    for i in range(k):
        c = surface.getCanvas(); c.resetMatrix()
        c.save(); draw(c, t + i / k * .55 / FPS, t); c.restore()
        np.add(total, px, out=total)
    dx, dy = (n * 37) % 64, (n * 23) % 64
    np.multiply(total, 1 / k, out=light, dtype=np.float32)
    light += grain()[dy:dy + H, dx:dx + W]
    np.clip(light, 0, 255, out=light)
    return light.astype(np.uint8)


def second(s):
    """One second of film as its own little file; they are joined without encoding again."""
    out, tmp = cache / f"part-{s:03d}.mp4", cache / f"part-{s:03d}.tmp.mp4"
    enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb0", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
                            "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "medium", "-crf", "17", "-threads", "2", "-x264-params", "rc-lookahead=20",
                            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv", str(tmp)], stdin=subprocess.PIPE)
    for n in range(s * FPS, (s + 1) * FPS): enc.stdin.write(frame(n).tobytes())
    enc.stdin.close()
    if enc.wait(): raise SystemExit(f"second {s} did not encode")
    tmp.replace(out)
    return s


def prepare():
    film = cache / "film"
    if not film.exists():
        film.mkdir(parents=True)
        subprocess.run(["ffmpeg", "-v", "error", "-ss", str(FILM_FROM), "-i", str(build / "art/sintel.mkv"), "-t", str(FILM_TO - FILM_FROM), "-an", "-sn",
                        "-q:v", "2", str(film / "%04d.jpg")], check=True)


def main():
    prepare()
    if sys.argv[1] == "--still":
        out = pathlib.Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
        with Pool(min(6, len(sys.argv) - 3)) as pool: pool.starmap(still, [(out, float(t)) for t in sys.argv[3:]], 1)
        return
    seconds = range(int(T.LENGTH))
    # A second drawn after everything it is made of last changed is kept
    made = max(p.stat().st_mtime for p in [*here.glob("*.py"), *cap.glob("*.png"), *posters.glob("*.webp")])
    todo = [s for s in seconds if not (p := cache / f"part-{s:03d}.mp4").exists() or p.stat().st_mtime < made]
    with Pool(int(os.environ.get("JOBS", max(2, (os.cpu_count() or 4) // 2)))) as pool:
        for i, s in enumerate(pool.imap_unordered(second, todo), 1): print(f"\r{i}/{len(todo)} s", end="", flush=True)
    print()
    parts = cache / "parts.txt"
    parts.write_text("".join(f"file 'part-{s:03d}.mp4'\n" for s in seconds))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", str(parts), "-c", "copy", sys.argv[1]], check=True)


def still(out, t):
    px = frame(round(t * FPS)); px[..., 3] = 255
    skia.Image.fromarray(px, colorType=skia.kRGBA_8888_ColorType).save(str(out / f"{t:06.2f}.png"))


if __name__ == "__main__":
    main()
