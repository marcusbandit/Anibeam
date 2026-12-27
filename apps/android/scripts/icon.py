#!/usr/bin/env python3
"""Draws the desktop's icons for the phone.

    scripts/icon.py house calendar cog    writes app/src/main/res/drawable/ic_<name>.xml
    scripts/icon.py --all-used            again, for every icon already there

The SVGs are the desktop's (apps/desktop/assets/icons), so an icon is one drawing on both.
"""
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
SVG = ROOT / "../desktop/assets/icons"
OUT = ROOT / "app/src/main/res/drawable"


def num(e, key, default=0.0):
    return float(e.get(key, default))


def path_of(e):
    """The element as path data; None for one that draws nothing."""
    tag = e.tag.split("}")[-1]
    if tag == "path":
        return e.get("d")
    if tag == "line":
        return f"M{num(e,'x1'):g},{num(e,'y1'):g}L{num(e,'x2'):g},{num(e,'y2'):g}"
    if tag in ("polyline", "polygon"):
        p = re.findall(r"-?[\d.]+", e.get("points"))
        pts = [f"{x},{y}" for x, y in zip(p[::2], p[1::2])]
        return "M" + "L".join(pts) + ("Z" if tag == "polygon" else "")
    if tag in ("circle", "ellipse"):
        cx, cy = num(e, "cx"), num(e, "cy")
        rx, ry = num(e, "rx", e.get("r", 0)), num(e, "ry", e.get("r", 0))
        return (f"M{cx-rx:g},{cy:g}a{rx:g},{ry:g} 0 1,0 {2*rx:g},0"
                f"a{rx:g},{ry:g} 0 1,0 {-2*rx:g},0")
    if tag == "rect":
        x, y, w, h = (num(e, k) for k in ("x", "y", "width", "height"))
        r = num(e, "rx", e.get("ry", 0))
        if not r:
            return f"M{x:g},{y:g}h{w:g}v{h:g}h{-w:g}Z"
        return (f"M{x+r:g},{y:g}h{w-2*r:g}a{r:g},{r:g} 0 0,1 {r:g},{r:g}v{h-2*r:g}"
                f"a{r:g},{r:g} 0 0,1 {-r:g},{r:g}h{-(w-2*r):g}a{r:g},{r:g} 0 0,1 {-r:g},{-r:g}"
                f"v{-(h-2*r):g}a{r:g},{r:g} 0 0,1 {r:g},{-r:g}Z")
    return None


def draw(name):
    svg = ET.parse(SVG / f"{name}.svg").getroot()
    box = [float(v) for v in svg.get("viewBox", "0 0 24 24").split()]
    paths = []

    def walk(e, style):
        style = {**style, **{k: e.get(k) for k in ("fill", "stroke", "stroke-width") if e.get(k)}}
        d = path_of(e)
        if d:
            a = [f'android:pathData="{d}"']
            if style.get("fill", "black") != "none":
                a.append('android:fillColor="#fff"')
            if style.get("stroke", "none") != "none":
                a += ['android:strokeColor="#fff"',
                      f'android:strokeWidth="{style.get("stroke-width", "1")}"',
                      'android:strokeLineCap="round"', 'android:strokeLineJoin="round"']
            paths.append("    <path " + "\n        ".join(a) + " />")
        for c in e:
            walk(c, style)

    walk(svg, {})
    flip = '\n    android:autoMirrored="true"' if re.match(r"(arrow|chevron)s?-(left|right)$", name) else ""
    out = OUT / f"ic_{name.replace('-', '_')}.xml"
    out.write_text(
        '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
        f'    android:width="24dp" android:height="24dp"{flip}\n'
        f'    android:viewportWidth="{box[2]:g}" android:viewportHeight="{box[3]:g}">\n'
        + "\n".join(paths) + "\n</vector>\n")
    print(out.relative_to(ROOT))


names = sys.argv[1:]
if names == ["--all-used"]:
    names = [p.stem[3:].replace("_", "-") for p in OUT.glob("ic_*.xml") if not p.stem.startswith("ic_glyph")]
if not names:
    sys.exit(__doc__)
OUT.mkdir(parents=True, exist_ok=True)
for n in names:
    draw(n)
