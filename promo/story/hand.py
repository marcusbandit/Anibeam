"""The pen: everything in the film is drawn with these few strokes.

A shape is a list of points. It is filled a little off its own outline, like a cheap print, and inked
with a line that wanders. The wander is a smooth field over the page that changes six times a second,
so lines breathe the way redrawn frames do and never crawl."""
import contextlib, functools, math, os, pathlib, re
os.environ.setdefault("FONTCONFIG_FILE", str(pathlib.Path(__file__).resolve().parent.parent / "fonts.conf"))

import numpy as np
import skia
import uharfbuzz as hb

W, H = 1920, 1080
PAPER, INK, YELLOW, GOLD = 0xFFFFF6E0, 0xFF2A2320, 0xFFFDC901, 0xFFE3AE00
WHITE, CORAL, SKY, LEAF, PLUM, PINK, NIGHT, TEAL, ORANGE, CREAM = (0xFFFFFDF6, 0xFFF27A5E, 0xFF9AD0E6, 0xFF86B97F, 0xFF6F5A96, 0xFFF7B9B2, 0xFF2D2A4A, 0xFF4FA3A0, 0xFFF2994B, 0xFFFFE9B0)
boil = 0            # which redrawing of the lines this frame shows
HERE = pathlib.Path(__file__).resolve().parent
FONTS = HERE.parent / "build/story/fonts"


# ---- time ---------------------------------------------------------------------------------------

def clamp(v, a=0.0, b=1.0): return max(a, min(b, v))
def lerp(a, b, p): return a + (b - a) * p
def smooth(p): return p * p * (3 - 2 * p)
def out(p): return 1 - (1 - p) ** 3
def into(p): return p ** 3
def spring(p): return 1 - math.exp(-6.5 * p) * math.cos(9.5 * p) if p < 1 else 1.0
def seg(t, a, b, ease=smooth): return ease(clamp((t - a) / (b - a)))


def lane(t, *stops):
    """A value that moves between (time, value) stops and rests on them; a value may be a tuple."""
    if t <= stops[0][0]: return stops[0][1]
    for (a, u), (b, v) in zip(stops, stops[1:]):
        if t < b:
            p = smooth((t - a) / (b - a))
            return tuple(lerp(x, y, p) for x, y in zip(u, v)) if isinstance(u, tuple) else lerp(u, v, p)
    return stops[-1][1]


# ---- shapes -------------------------------------------------------------------------------------

def dense(pts, closed=True, step=9.0):
    p = np.asarray(pts, float); step = min(step, max(1.2, np.ptp(p, axis=0).max() / 9))
    q = np.vstack([p, p[:1]]) if closed else p
    d = np.r_[0, np.cumsum(np.hypot(*np.diff(q, axis=0).T))]
    n = max(3, int(d[-1] / step))
    at = np.linspace(0, d[-1], n, endpoint=not closed)
    return np.c_[np.interp(at, d, q[:, 0]), np.interp(at, d, q[:, 1])]


def box(x, y, w, h, r=0): return quad([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], r)


def quad(pts, r=0):
    """A polygon with its corners rounded by r (one radius, or one a corner)."""
    p = np.asarray(pts, float); n = len(p); rs = r if isinstance(r, (list, tuple)) else [r] * n
    out_ = []
    for i in range(n):
        a, b, c = p[i - 1], p[i], p[(i + 1) % n]
        u, v = a - b, c - b
        lu, lv = np.hypot(*u), np.hypot(*v)
        k = min(rs[i], lu / 2, lv / 2)
        if k < .5: out_.append(b); continue
        s, e = b + u / lu * k, b + v / lv * k
        for q in np.linspace(0, 1, 8): out_.append((1 - q) ** 2 * s + 2 * q * (1 - q) * b + q * q * e)
    return np.array(out_)


def oval(x, y, rx, ry=None, a=0, b=360):
    ry = rx if ry is None else ry
    q = np.radians(np.linspace(a, b, max(28, int((rx + ry) * .35)), endpoint=abs(b - a) < 360))
    return np.c_[x + np.cos(q) * rx, y + np.sin(q) * ry]


def curve(pts, closed=False, each=12):
    """A smooth line through its points."""
    p = np.asarray(pts, float); n = len(p)
    g = (lambda i: p[i % n]) if closed else (lambda i: p[max(0, min(n - 1, i))])
    q = np.linspace(0, 1, each, endpoint=False)[:, None]; out_ = []
    for i in range(n if closed else n - 1):
        a, b, c, d = g(i - 1), g(i), g(i + 1), g(i + 2)
        out_.append(.5 * (2 * b + (c - a) * q + (2 * a - 5 * b + 4 * c - d) * q ** 2 + (3 * b - a - 3 * c + d) * q ** 3))
    if not closed: out_.append(p[-1:])
    return np.vstack(out_)


# ---- ink ----------------------------------------------------------------------------------------

def wander(p, b, amp):
    x, y = p[:, 0], p[:, 1]; k = b * 2.4
    dx = np.sin(x * .021 + y * .034 + k) + .6 * np.sin(y * .067 - x * .013 + 1.7 * k + 1)
    dy = np.sin(y * .024 - x * .031 + 1.3 * k + 2) + .6 * np.sin(x * .071 + y * .017 + 2.1 * k)
    return p + np.c_[dx, dy] * amp


def path_of(p, closed):
    path = skia.Path(); path.addPoly([skia.Point(float(x), float(y)) for x, y in p], closed)
    return path


def colour(c, alpha=1.0):
    p = skia.Paint(Color=c, AntiAlias=True); p.setAlphaf(p.getAlphaf() * clamp(alpha)); return p


def pen(c, pts, fill=None, w=7.0, ink=INK, closed=True, on=1.0, alpha=1.0, amp=1.5, off=(4, 4), corners=True):
    """Fill, then ink. `on` is how much of the line has been drawn; the colour follows it in."""
    if on <= 0 or alpha <= 0: return
    p = wander(dense(pts, closed), boil, amp)
    if fill is not None:
        c.save(); c.translate(*off)
        c.drawPath(path_of(p, True), colour(fill, alpha * (clamp(on * 2 - 1) if closed else 1)))
        c.restore()
    if not w or ink is None: return
    if on < 1:
        n = max(2, int(len(p) * on)); p, closed = p[:n], False
    paint = colour(ink, alpha); paint.setStyle(skia.Paint.kStroke_Style)
    paint.setStrokeCap(skia.Paint.kRound_Cap); paint.setStrokeJoin(skia.Paint.kRound_Join); paint.setStrokeWidth(w * .88)
    c.drawPath(path_of(p, closed), paint)
    # Where the hand pressed harder
    hard = np.sin(p[:, 0] * .017 + p[:, 1] * .023 + 1.1) > .35
    paint.setStrokeWidth(w * 1.12); run = []
    for q, h in [*zip(p, hard), (None, False)]:
        if h: run.append(q)
        else:
            if len(run) > 2: c.drawPath(path_of(np.array(run), False), paint)
            run = []


def cut(c, contours, fill, w=0.0, ink=INK, alpha=1.0, amp=.8, off=(0, 0)):
    """Several outlines as one shape, holes and all: a logo, redrawn with the same pen."""
    path = skia.Path(); path.setFillType(skia.PathFillType.kEvenOdd)
    for p in contours: path.addPoly([skia.Point(float(x), float(y)) for x, y in wander(dense(p), boil, amp)], True)
    c.save(); c.translate(*off); c.drawPath(path, colour(fill, alpha)); c.restore()
    if w:
        paint = colour(ink, alpha); paint.setStyle(skia.Paint.kStroke_Style); paint.setStrokeJoin(skia.Paint.kRound_Join); paint.setStrokeWidth(w); c.drawPath(path, paint)


def svg(d, scale=1.0, dx=0.0, dy=0.0):
    """The outlines in an SVG path, as points. Lines and cubic curves are all these logos use."""
    tok = re.findall(r"[a-zA-Z]|-?\d*\.\d+|-?\d+", d); out_, now, i, x, y, cmd = [], [], 0, 0.0, 0.0, "M"
    def take(n):
        nonlocal i
        i += n; return [float(v) for v in tok[i - n:i]]
    while i < len(tok):
        if tok[i].isalpha(): cmd = tok[i]; i += 1
        k, ox, oy = cmd.upper(), *((x, y) if cmd.islower() else (0, 0))
        if k == "Z": x, y = now[0]; out_.append(now); now = []; continue
        if k == "M":
            a = take(2); x, y = ox + a[0], oy + a[1]
            if now: out_.append(now)
            now = [(x, y)]; cmd = "l" if cmd.islower() else "L"
        elif k == "L": a = take(2); x, y = ox + a[0], oy + a[1]; now.append((x, y))
        elif k == "H": x = ox + take(1)[0]; now.append((x, y))
        elif k == "V": y = oy + take(1)[0]; now.append((x, y))
        elif k == "C":
            a = take(6); p = np.array([(x, y), *((ox + a[j], oy + a[j + 1]) for j in (0, 2, 4))])
            for q in np.linspace(0, 1, 11)[1:]: now.append(tuple((1 - q) ** 3 * p[0] + 3 * q * (1 - q) ** 2 * p[1] + 3 * q * q * (1 - q) * p[2] + q ** 3 * p[3]))
            x, y = now[-1]
        else: raise ValueError(cmd)
    if now: out_.append(now)
    return [np.array(p) * scale + (dx, dy) for p in out_]


def line(c, pts, w=7.0, ink=INK, on=1.0, alpha=1.0, amp=1.5): pen(c, pts, None, w, ink, False, on, alpha, amp)


def flat(c, pts, fill, alpha=1.0, amp=1.5): pen(c, pts, fill, 0, None, True, 1, alpha, amp, (0, 0))


def dot(c, x, y, r, fill=INK, alpha=1.0): c.drawPath(path_of(wander(oval(x, y, r), boil, r * .03), True), colour(fill, alpha))


@contextlib.contextmanager
def at(c, x=0, y=0, s=1.0, r=0.0, sx=1.0, sy=1.0):
    c.save(); c.translate(x, y); c.rotate(r); c.scale(s * sx, s * sy)
    try: yield
    finally: c.restore()


@contextlib.contextmanager
def inside(c, pts):
    c.save(); c.clipPath(path_of(wander(dense(pts), boil, 1.5), True), True)
    try: yield
    finally: c.restore()


@contextlib.contextmanager
def faded(c, alpha):
    if alpha < 1: c.saveLayerAlpha(None, round(255 * clamp(alpha)))
    else: c.save()
    try: yield
    finally: c.restore()


# ---- type ---------------------------------------------------------------------------------------

@functools.cache
def face(file, axes):
    path = str(FONTS / file if (FONTS / file).exists() else HERE.parent.parent / "apps/desktop/assets/fonts" / file)
    base, font = skia.Typeface.MakeFromFile(path), hb.Font(hb.Face(hb.Blob.from_file_path(path)))
    if axes:
        VP = skia.FontArguments.VariationPosition
        coords = VP.Coordinates([VP.Coordinate(int.from_bytes(k.encode()), v) for k, v in axes])     # Skia only borrows these
        args = skia.FontArguments(); args.setVariationDesignPosition(VP(coords))
        base = base.makeClone(args); font.set_variations(dict(axes))
    sk = skia.Font(base, 1000); sk.setHinting(skia.FontHinting.kNone); sk.setSubpixel(True)
    return sk, font, hb.Face(hb.Blob.from_file_path(path)).upem


BRAND = ("Archivo-Variable-ExtraBold.ttf", (("wdth", 118), ("wght", 760)))
TALK = ("fredoka.ttf", (("wdth", 100), ("wght", 500)))
SMALL = ("fredoka.ttf", (("wdth", 100), ("wght", 450)))
FILE = ("shantell.ttf", (("wght", 500),))


@functools.lru_cache(2000)
def shaped(s, style):
    if not s: return skia.Path(), 0.0
    sk, font, upem = face(*style)
    buf = hb.Buffer(); buf.add_str(s); buf.guess_segment_properties(); hb.shape(font, buf)
    path, x = skia.Path(), 0.0
    for g, p in zip(buf.glyph_infos, buf.glyph_positions):
        glyph = sk.getPath(g.codepoint)
        if glyph is not None: path.addPath(glyph, (x + p.x_offset) * 1000 / upem, 0)
        x += p.x_advance
    return path, x / upem


def width(s, size, style=TALK): return shaped(s, style)[1] * size


def text(c, s, x, y, size, ink=INK, style=TALK, alpha=1.0, align=.5):
    if alpha <= 0 or not s: return
    path, w = shaped(s, style)
    with at(c, x - w * size * align, y, size / 1000): c.drawPath(path, colour(ink, alpha))


def say(c, t, start, end, s, y=168, size=92, ink=INK, x=W / 2, align=.5):
    """A caption: its words hop in one after another, and it leaves all at once."""
    if not start <= t <= end + .3: return
    gone = seg(t, end, end + .25, into); left = x - width(s, size) * align
    for k, word in enumerate(s.split(" ")):
        p = clamp((t - start - k * .085) / .5)
        if p > 0:
            w = width(word, size)
            with at(c, left + w / 2, y - size * .3 + (1 - spring(p)) * 46 - gone * 30, .6 + .4 * spring(p)):
                text(c, word, 0, size * .3, size, ink, TALK, min(1, p * 5) * (1 - gone))
        left += width(word + " ", size)
