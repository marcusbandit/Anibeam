#!/usr/bin/env python3
"""Turns the logo, the icons and the typeface into what Blender can extrude.

usage: outlines.py <out dir>      (needs fonttools)"""
import json, pathlib, re, sys

from fontTools.pens.recordingPen import RecordingPen
from fontTools.svgLib import SVGPath
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

root = pathlib.Path(__file__).resolve().parents[2]
icons = root / "apps/desktop/assets/icons"
out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)


def flat(svg, steps=14):
    """Every contour as points, with y up, and whether it closes."""
    pen = RecordingPen(); SVGPath.fromstring(svg.encode()).draw(pen); runs = []
    for op, args in pen.value:
        if op == "moveTo": runs.append([[args[0]], False])
        elif op == "lineTo": runs[-1][0].append(args[0])
        elif op in ("curveTo", "qCurveTo"):
            p = [runs[-1][0][-1], *args]
            for i in range(1, steps + 1):
                t = i / steps; q = p
                while len(q) > 1: q = [((1 - t) * a[0] + t * b[0], (1 - t) * a[1] + t * b[1]) for a, b in zip(q, q[1:])]
                runs[-1][0].append(q[0])
        elif op == "closePath": runs[-1][1] = True
    neat = []
    for pts, closed in runs:
        keep = [pts[0]]
        for p in pts[1:]:
            if abs(p[0] - keep[-1][0]) + abs(p[1] - keep[-1][1]) > 1e-3: keep.append(p)
        if len(keep) > 2 and abs(keep[0][0] - keep[-1][0]) + abs(keep[0][1] - keep[-1][1]) < 1e-2: keep.pop(); closed = True
        if len(keep) > 1: neat.append([[[round(x, 3), round(-y, 3)] for x, y in keep], closed])
    return neat


def path(d): return f'<svg xmlns="http://www.w3.org/2000/svg"><path d="{d}"/></svg>'


logos = (root / "promo/story/logos.py").read_text()
poly = re.findall(r'_poly\("([^"]+)"\)', logos)
drawn = {"glyph": flat((root / "assets/logo/glyph.svg").read_text()),
         "anilist_l": flat(path(re.search(r'_L = svg\("([^"]+)"', logos)[1])), "anilist_a": flat(path(re.search(r'_A = svg\("([^"]+)"', logos)[1])),
         "mal": [r for p in poly for r in flat(path("M" + p + "Z"))] + flat(path(re.search(r'svg\("(M132[^"]+)"', logos)[1]))}
for name in ("house", "layers", "calendar", "heart", "check", "cast"):
    if (icons / f"{name}.svg").exists(): drawn[name] = flat((icons / f"{name}.svg").read_text())
    else: print("no icon", name)
(out / "outlines.json").write_text(json.dumps(drawn))

for name, file, weight, width in (("bold", "SemiBold", 700, 112), ("medium", "Regular", 500, 104)):
    f = TTFont(root / f"apps/desktop/assets/fonts/Archivo-Variable-{file}.ttf")
    axes = {a.axisTag: (a.minValue, a.maxValue) for a in f["fvar"].axes}
    want = {"wght": weight, "wdth": width}
    instantiateVariableFont(f, {k: min(max(want.get(k, lo), lo), hi) for k, (lo, hi) in axes.items()}, inplace=True); f.save(out / f"{name}.ttf")
    print(name, axes)
