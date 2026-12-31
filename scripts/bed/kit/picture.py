"""Reads pictures back: a PNG into pixels with nothing but the standard library, and the
second a coded clip (`clips.py`) shows wherever the player drew it."""

import pathlib
import struct
import zlib

from .clips import ASS_BOX, BAND, PALETTE, PGS_BOX


class Image:
    def __init__(self, width, height, rows):
        self.width, self.height, self.rows = width, height, rows

    def at(self, x, y):
        x = max(0, min(self.width - 1, int(x)))
        y = max(0, min(self.height - 1, int(y)))
        row = self.rows[y]
        return tuple(row[x * 3: x * 3 + 3])

    def patch(self, x, y, r=3):
        """The median colour of a little square around a point, which no edge or dot of
        noise moves."""
        got = [self.at(x + dx, y + dy) for dx in range(-r, r + 1) for dy in range(-r, r + 1)]
        return tuple(sorted(c[i] for c in got)[len(got) // 2] for i in range(3))

    def count(self, box, test):
        x0, y0, x1, y1 = (int(v) for v in box)
        n = 0
        for y in range(max(0, y0), min(self.height, y1)):
            row = self.rows[y]
            for x in range(max(0, x0), min(self.width, x1)):
                if test(row[x * 3], row[x * 3 + 1], row[x * 3 + 2]):
                    n += 1
        return n


def read(path) -> Image:
    data = pathlib.Path(path).read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path} is no PNG")
    i, idat, head = 8, b"", None
    while i < len(data):
        n, kind = struct.unpack(">I4s", data[i:i + 8])
        body = data[i + 8:i + 8 + n]
        if kind == b"IHDR":
            head = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        i += 12 + n
    w, h, depth, ctype, _, _, interlace = head
    if depth not in (8, 16) or interlace or ctype not in (2, 6):
        raise ValueError(f"{path}: a PNG of depth {depth}, type {ctype}, interlace {interlace} is not read here")
    # Filters work on bytes, a 16 bit sample being two; only its high byte is kept
    size = depth // 8
    bpp = (3 if ctype == 2 else 4) * size
    raw = zlib.decompress(idat)
    stride = w * bpp
    rows, prev = [], bytearray(stride)
    for y in range(h):
        f = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for x in range(stride):
            a = line[x - bpp] if x >= bpp else 0
            b = prev[x]
            c = prev[x - bpp] if x >= bpp else 0
            if f == 1:
                line[x] = (line[x] + a) & 255
            elif f == 2:
                line[x] = (line[x] + b) & 255
            elif f == 3:
                line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        prev = line
        channels = bpp // size
        rows.append(line if bpp == 3 else bytearray(
            v for k, v in enumerate(line) if k % size == 0 and (k // size) % channels < 3))
    return Image(w, h, rows)


def frame_box(img: Image, aspect=16 / 9, box=None):
    """Where the picture sits: centred and fitted to the window, as mpv draws it."""
    x0, y0, x1, y1 = box or (0, 0, img.width, img.height)
    w, h = x1 - x0, y1 - y0
    if w / h > aspect:
        pw, ph = h * aspect, h
    else:
        pw, ph = w, w / aspect
    return (x0 + (w - pw) / 2, y0 + (h - ph) / 2, pw, ph)


def nearest(colour):
    """The palette's index nearest a colour, and how far it is."""
    d = [sum((a - b) ** 2 for a, b in zip(colour, p)) ** 0.5 for p in PALETTE]
    best = min(range(len(PALETTE)), key=d.__getitem__)
    return best, d[best]


def second(path, aspect=16 / 9, inner=1.0) -> dict:
    """The second a coded clip shows in a picture of the player: `{"second", "hue", "ok",
    "why"}`. `inner` is the share of the frame's height that is picture, for a letterboxed
    clip that is not cropped."""
    img = read(path)
    fx, fy, fw, fh = frame_box(img, aspect)
    fy, fh = fy + fh * (1 - inner) / 2, fh * inner
    mid = fy + fh * (BAND[0] + BAND[1]) / 2
    bits = []
    for k in range(8):
        c = img.patch(fx + fw * (0.15 + 0.1 * k), mid)
        bits.append(1 if sum(c) / 3 > 128 else 0)
    n = sum(b << k for k, b in enumerate(bits))
    samples = [img.patch(fx + fw * 0.05, mid), img.patch(fx + fw * 0.5, fy + fh * 0.25), img.patch(fx + fw * 0.95, mid)]
    hues = [nearest(c) for c in samples]
    hue = hues[0][0] if len({h for h, _ in hues}) == 1 else None
    ok = hue is not None and all(d < 140 for _, d in hues) and n % 6 == hue
    why = "" if ok else f"cells {bits} say {n}, the colours {samples} say {[h for h, _ in hues]}"
    return {"second": n if ok else None, "read": n, "hue": hue, "ok": ok, "why": why}


def box_colour(path, box, aspect=16 / 9):
    """The median colour inside a box given as fractions of the frame."""
    img = read(path)
    fx, fy, fw, fh = frame_box(img, aspect)
    x0, y0, x1, y1 = box
    cx, cy = fx + fw * (x0 + x1) / 2, fy + fh * (y0 + y1) / 2
    return img.patch(cx, cy, r=max(2, int(min((x1 - x0) * fw, (y1 - y0) * fh) / 4)))


def bright(path, box, aspect=16 / 9) -> int:
    """How many nearly white pixels there are in a box given as fractions of the frame: the
    clip's colours are never white outside the cells, so these are words drawn over it. A box
    that reaches the frame's foot goes on to the window's, as mpv puts words in a black bar."""
    img = read(path)
    fx, fy, fw, fh = frame_box(img, aspect)
    x0, y0, x1, y1 = box
    return img.count((fx + fw * x0, fy + fh * y0, fx + fw * x1, img.height if y1 >= 1 else fy + fh * y1),
                     lambda r, g, b: r > 215 and g > 215 and b > 215)


__all__ = ["ASS_BOX", "PGS_BOX", "Image", "box_colour", "bright", "frame_box", "read", "second"]
