"""The look of anibeam.app: slate, hairlines, soft shadows, and yellow beams at the logo's angle. By day the same in the app's light theme.

The drawn shows come from ../story and are only ever pictures here; nothing around them wobbles."""
import pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "story"))
import hand
import shows
from hand import *

HERE = pathlib.Path(__file__).resolve().parent         # hand has one of its own

BG, FG, FG2, FG3, FG4 = 0xFF0E1015, 0xFFF4F5F7, 0xFFB4B6BC, 0xFF8A8D95, 0xFF55585F
S0, S1, S2, S3, S4 = 0xFF121419, 0xFF16181E, 0xFF1C1E24, 0xFF24262D, 0xFF31343D
YELLOW, HOT, INK, DONE, SEEN, WHITE = 0xFFFDC901, 0xFFFFEEAA, 0xFF0D0E11, 0xFF46E0C4, 0xFF8CCB86, 0xFFFFFFFF
TILT = -30
FINE = skia.SamplingOptions(skia.FilterMode.kLinear, skia.MipmapMode.kLinear)


# ---- day and night ------------------------------------------------------------------------------

# Everything is written down in its night colours, and paint() and fade() turn them over by day
DAY = {0x0E1015: 0xF8F5ED, 0xF4F5F7: 0x0E1220, 0xB4B6BC: 0x4A5162, 0x8A8D95: 0x6E7382, 0x55585F: 0xB5B5B4,
       0x121419: 0xF6F3EB, 0x16181E: 0xFCFAF5, 0x1C1E24: 0xFFFDF9, 0x24262D: 0xF5F1E8, 0x31343D: 0xFFFDF9,
       0xFFEEAA: 0xFFE27A, 0x46E0C4: 0x14A08A, 0x8CCB86: 0x4DB38C, 0x000000: 0x2A2A3C}
tones, page = DAY, DAY       # what things are painted in, and the page their shadows fall on


@contextlib.contextmanager
def night(whole=True):
    """The lights are down in here. With whole=False only the thing itself is dark, on a bright page."""
    global tones, page
    was = tones, page; tones = {}; page = {} if whole else page
    try: yield
    finally: tones, page = was


@contextlib.contextmanager
def day():
    global tones
    was, tones = tones, DAY
    try: yield
    finally: tones = was


def tone(fill):
    if tones and fill & 0xFFFFFF == 0xFFFFFF and fill >> 24 < 255: fill &= 0xFF0E1220       # a faint white is a line, and by day lines are dark
    return fill & 0xFF000000 | tones.get(fill & 0xFFFFFF, fill & 0xFFFFFF)


def bezier(x1, y1, x2, y2):
    q = np.linspace(0, 1, 400); xs, ys = (3 * (1 - q) ** 2 * q * a + 3 * (1 - q) * q * q * b + q ** 3 for a, b in ((x1, x2), (y1, y2)))
    return lambda p: float(np.interp(p, xs, ys))


ease = bezier(.2, .7, .2, 1)            # the site's one curve
swap = bezier(.4, 0, .22, .96)


def way(t, a, b, e=ease): return e(clamp((t - a) / (b - a)))


# ---- surfaces -----------------------------------------------------------------------------------

def rrect(x, y, w, h, r): return skia.RRect.MakeRectXY(skia.Rect.MakeXYWH(x, y, w, h), r, r)


def shape(pts):
    p = skia.Path(); p.addPoly([skia.Point(float(x), float(y)) for x, y in pts], True); return p


def paint(fill, alpha=1.0, blur=0.0, stroke=0.0):
    if fill == 0xFF000000 and page: fill = 0xFF2A2A3C; alpha *= .3         # a shadow
    elif fill == WHITE and alpha < .3: fill = tone(0xFEFFFFFF)
    else: fill = tone(fill)
    p = colour(fill, alpha); p.setDither(True)
    if blur: p.setMaskFilter(skia.MaskFilter.MakeBlur(skia.kNormal_BlurStyle, blur))
    if stroke: p.setStyle(skia.Paint.kStroke_Style); p.setStrokeWidth(stroke); p.setStrokeCap(skia.Paint.kRound_Cap); p.setStrokeJoin(skia.Paint.kRound_Join)
    return p


def fade(stops, a, b, alpha=1.0):
    """A straight gradient from point a to point b; stops are (place, colour)."""
    p = skia.Paint(AntiAlias=True, Dither=True); p.setShader(skia.GradientShader.MakeLinear([skia.Point(*a), skia.Point(*b)], [tone(s[1]) for s in stops], [s[0] for s in stops])); p.setAlphaf(clamp(alpha)); return p


def put(c, thing, p): (c.drawRRect if isinstance(thing, skia.RRect) else c.drawPath)(thing, p)


def slab(c, x, y, w, h, r, top=S2, low=S1, shadow=1.0, edge=.09, alpha=1.0):
    """A solid panel: shadow, a dark slope of colour, a hairline, and light along its top edge."""
    if alpha <= 0: return
    s = rrect(x, y, w, h, r)
    if shadow: c.save(); c.clipRRect(s, skia.ClipOp.kDifference, True); c.drawRRect(rrect(x + 4, y + 22, w - 8, h, r), paint(0xFF000000, .5 * shadow * alpha, 30)); c.restore()
    c.drawRRect(s, fade([(0, top), (1, low)], (x, y), (x, y + h), alpha)); hair(c, x, y, w, h, r, edge * alpha)


def hair(c, x, y, w, h, r, a=.09, fill=WHITE, wide=1.6):
    p = paint(fill, a, 0, wide); c.drawRRect(rrect(x + .8, y + .8, w - 1.6, h - 1.6, r), p)
    c.save(); c.clipRect(skia.Rect.MakeXYWH(x, y, w, max(4, r * .7))); c.drawRRect(rrect(x + .8, y + .8, w - 1.6, h - 1.6, r), p); c.restore()


@contextlib.contextmanager
def within(c, x, y, w, h, r):
    c.save(); c.clipRRect(rrect(x, y, w, h, r), True)
    try: yield
    finally: c.restore()


def stroke(c, pts, w, fill=FG, alpha=1.0, blur=0.0):
    p = skia.Path(); p.addPoly([skia.Point(float(x), float(y)) for x, y in pts], False); c.drawPath(p, paint(fill, alpha, blur, w))


# ---- light --------------------------------------------------------------------------------------

@functools.cache
def halo_():
    """A round glow, soft enough to have no edge."""
    y, x = np.mgrid[-1:1:512j, -1:1:512j]; a = np.clip(1 - np.hypot(x, y), 0, 1) ** 2.2
    return white(a)


def white(a, warm=None):
    """A picture of light from how much there is of it, noisy by less than a step so it never bands."""
    a = np.clip(a * 255 + np.random.default_rng(3).random(a.shape) - .5, 0, 255) / 255
    rgb = np.ones((*a.shape, 3)) if warm is None else warm
    return skia.Image.fromarray(np.dstack([rgb * a[..., None], a]).__mul__(255).round().astype(np.uint8).copy(), skia.ColorType.kRGBA_8888_ColorType, skia.AlphaType.kPremul_AlphaType)


def lit(alpha, fill=None):
    p = skia.Paint(AntiAlias=True, Dither=True, BlendMode=skia.BlendMode.kSrcOver if tones else skia.BlendMode.kPlus); p.setAlphaf(clamp(alpha))
    if fill is not None: p.setColorFilter(skia.ColorFilters.Blend(tone(fill), skia.BlendMode.kSrcIn))
    return p


def glow(c, x, y, rx, fill=YELLOW, alpha=.3, ry=None):
    if alpha <= 0 or rx <= 0: return
    ry = ry or rx; c.drawImageRect(halo_(), skia.Rect.MakeWH(512, 512), skia.Rect.MakeXYWH(x - rx, y - ry, rx * 2, ry * 2), FINE, lit(alpha, fill))


@functools.cache
def ray_(bright):
    """A beam lying flat, 1600 by 160: a hot core, a glow around it, both dying out at the ends."""
    x, y = np.linspace(0, 1, 1600)[None], np.abs(np.arange(160) - 79.5)[:, None]
    along = np.interp(x, [0, .32, .7, 1], [0, .8, 1, 0]) ** 1.4
    if bright: a = np.clip(np.exp(-(y / 3) ** 4) + np.exp(-(y / 22) ** 2) * .22, 0, 1); return white(a * along, np.broadcast_to(np.array([253, 201, 1]) / 255, (160, 1600, 3)))
    core, near, wide = np.exp(-(y / 1.5) ** 2), np.exp(-(y / 9) ** 2) * .3, np.exp(-(y / 32) ** 2) * .13
    a = np.clip(core + near + wide, 0, 1); hot = core / np.maximum(core + near + wide, 1e-6)
    rgb = np.array([253, 201, 1]) / 255 * (1 - hot[..., None]) + np.array([255, 238, 170]) / 255 * hot[..., None]
    return white(a * along, np.broadcast_to(rgb, (160, 1600, 3)))


def beam(c, x, y, long, on=1.0, size=1.0, alpha=1.0, glint=None, tilt=TILT, blur=False):
    """Light through (x, y), running up to the right. `on` is how far it has shot; `glint` a bright spot on its way."""
    if on <= 0 or alpha <= 0: return
    alpha *= min(1, on * 2.5)
    with at(c, x, y, r=tilt), at(c, -long * (1 - on)):
        h = 160 * size
        if blur: c.drawRect(skia.Rect.MakeXYWH(-long / 2, -26 * size, long, 52 * size), soft(long, size, alpha))
        else: c.drawImageRect(ray_(bool(tones)), skia.Rect.MakeWH(1600, 160), skia.Rect.MakeXYWH(-long / 2, -h / 2, long, h), FINE, lit(alpha))
        if glint is not None and 0 < glint < 1: glow(c, -long / 2 + long * glint, 0, 190 * size, HOT, .9 * alpha * math.sin(glint * math.pi), 13 * size)


def soft(long, size, alpha):
    p = fade([(0, 0x00FDC901), (.4, 0x40FDC901), (.65, 0x55FFE278), (1, 0x00FDC901)], (-long / 2, 0), (long / 2, 0), alpha)
    p.setMaskFilter(skia.MaskFilter.MakeBlur(skia.kNormal_BlurStyle, 20 * size)); p.setBlendMode(skia.BlendMode.kSrcOver if tones else skia.BlendMode.kPlus); return p


def ground(c):
    """The page. One flat colour: a slope this faint is only a few steps in a video, and shows as blocks."""
    c.clear(tone(BG))


def wire(c, pts, on=1.0, w=6.0, alpha=1.0):
    """A cable of light."""
    if on <= 0 or alpha <= 0: return
    if tones: w *= 1.3
    p = dense(pts, False, 5); p = p[:max(2, int(len(p) * clamp(on)))]
    stroke(c, p, w * 3.2, YELLOW, .3 * alpha, 11); stroke(c, p, w, YELLOW, alpha); stroke(c, p, w * .34, HOT, .8 * alpha)


def along(pts, q): p = dense(pts, False, 5); return p[int(clamp(q) * (len(p) - 1))]


def spark(c, pts, q, r=1.0):
    if 0 < q < 1: x, y = along(pts, q); glow(c, x, y, 62 * r, HOT, 1); c.drawCircle(float(x), float(y), 9 * r, paint(WHITE))


# ---- type ---------------------------------------------------------------------------------------

def sans(wght, wdth=100): return (f"Archivo-Variable-{'Regular' if wght <= 500 else 'SemiBold' if wght <= 700 else 'ExtraBold'}.ttf", (("wdth", wdth), ("wght", wght)))


NAME, HEAD, BOLD, PLAIN, MONO = sans(780, 125), sans(660, 112), sans(640), sans(430), ("jetbrains.ttf", (("wght", 480),))
TIGHT = {NAME: -.05, HEAD: -.034, BOLD: -.008}


@functools.lru_cache(3000)
def laid(s, style):
    """The outline of a line of text at size 1000, set as tight as the site sets it."""
    sk, font, upem = face(*style); buf = hand.hb.Buffer(); buf.add_str(s); buf.guess_segment_properties(); hand.hb.shape(font, buf)
    path, x, track = skia.Path(), 0.0, TIGHT.get(style, 0) * 1000
    for g, p in zip(buf.glyph_infos, buf.glyph_positions):
        glyph = sk.getPath(g.codepoint)
        if glyph is not None: path.addPath(glyph, x + p.x_offset * 1000 / upem, 0)
        x += p.x_advance * 1000 / upem + track
    return path, (x - track) / 1000


def wide(s, size, style=BOLD): return laid(s, style)[1] * size


def text(c, s, x, y, size, ink=FG, style=BOLD, alpha=1.0, align=0.0):
    if alpha <= 0 or not s: return
    path, w = laid(s, style)
    with at(c, x - w * size * align, y, size / 1000):
        c.drawPath(path, paint(ink, alpha))


@functools.lru_cache(200)
def broken(s, size, room):
    """The lines s takes in that much room, as even as they can be."""
    def fill(r):
        lines = [""]
        for word in s.split(" "):
            if lines[-1] and wide(lines[-1] + " " + word, size, HEAD) > r: lines.append(word)
            else: lines[-1] = (lines[-1] + " " + word).strip()
        return lines
    best = fill(room)
    while room > 100 and len(fill(room - 10)) == len(best): room -= 10; best = fill(room)
    return best


def say(c, t, start, end, s, x=150, y=170, size=88, room=1600, align=0.0):
    """A headline: words rise into place 90 ms apart, wrapped to the room there is, and leave together."""
    if not start <= t <= end + .3: return
    gone, k = way(t, end, end + .28, into), 0
    for i, ln in enumerate(broken(s, size, room)):
        left = x - wide(ln, size, HEAD) * align
        for word in ln.split(" "):
            p = way(t, start + k * .08, start + k * .08 + .7); k += 1
            text(c, word, left, y + i * size * 1.06 + 44 * (1 - p) - 26 * gone, size, FG, HEAD, min(1, p * 1.4) * (1 - gone))
            left += wide(word, size, HEAD) + size * (.25 + TIGHT[HEAD])


# ---- the drawn shows, as pictures ---------------------------------------------------------------

@functools.cache
def art(i):
    was, hand.boil = hand.boil, 0; s = skia.Surface(660, 990); c = s.getCanvas(); c.scale(3.3, 3.3); c.translate(100, 150); c.scale(1.07, 1.07); c.translate(-100, -150); shows.ART[i](c, 0); hand.boil = was
    return s.makeImageSnapshot().withDefaultMipmaps()


def poster(c, i, x, y, w, alpha=1.0, shadow=.8, dim=0.0, r=.07, lift=0.0):
    """Show i in a card w wide with its middle at (x, y)."""
    if alpha <= 0: return
    h = w * 1.5; l, tp = x - w / 2, y - h / 2
    if shadow: c.drawRRect(rrect(l + 3, tp + w * .1, w - 6, h, w * r), paint(0xFF000000, .55 * shadow * alpha, w * .09))
    if lift: glow(c, x, y, w * 1.15, YELLOW, .5 * lift * alpha, h * .85)
    with within(c, l, tp, w, h, w * r):
        p = skia.Paint(AntiAlias=True); p.setAlphaf(alpha); c.drawImageRect(art(i), skia.Rect.MakeWH(660, 990), skia.Rect.MakeXYWH(l, tp, w, h), FINE, p)
        if dim: c.drawRect(skia.Rect.MakeXYWH(l, tp, w, h), paint(BG, dim * alpha))
    hair(c, l, tp, w, h, w * r, .13 * alpha)


# ---- the mark, and the pointer ------------------------------------------------------------------

@functools.cache
def icon(): return skia.Image.open(str(HERE.parent.parent / "assets/logo/logo.png")).withDefaultMipmaps()


def mark(c, x, y, size, alpha=1.0, shine=0.0):
    """The app's icon with its middle at (x, y)."""
    if alpha <= 0 or size <= 0: return
    if shine: glow(c, x, y, size * 2.6, YELLOW, .42 * shine * alpha)
    p = skia.Paint(AntiAlias=True); p.setAlphaf(clamp(alpha))
    with within(c, x - size / 2, y - size / 2, size, size, size * .23): c.drawImageRect(icon(), skia.Rect.MakeWH(icon().width(), icon().height()), skia.Rect.MakeXYWH(x - size / 2, y - size / 2, size, size), FINE, p)


ARROW = shape([(0, 0), (0, 25.5), (6.6, 19.6), (10.8, 29), (15, 27.2), (10.9, 18), (19.4, 17.6)])


def pointer(c, x, y, since=None, alpha=1.0, s=1.75):
    """The site's pointer; `since` is how long ago it clicked, which sends a ring out from its tip."""
    if alpha <= 0: return
    if since is not None and 0 <= since < .55:
        q = ease(since / .55); c.drawCircle(x, y, 14 + 44 * q, paint(YELLOW, .5 * (1 - q) * alpha, 9, 7)); c.drawCircle(x, y, 12 + 42 * q, paint(WHITE, .95 * (1 - q) * alpha, 0, 3.4))
    push = 1 - .13 * math.sin(clamp((since + .1) / .22) * math.pi) if since is not None and since > -.1 else 1
    with at(c, x, y, s * push):
        c.save(); c.translate(1, 3); c.drawPath(ARROW, paint(0xFF000000, .6 * alpha, 3)); c.restore()
        c.drawPath(ARROW, paint(WHITE, alpha)); c.drawPath(ARROW, paint(0xFF0B0C0F, alpha, 0, 1.5))
