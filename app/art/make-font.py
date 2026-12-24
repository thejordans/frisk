#!/usr/bin/env python3
"""Makes assets/fonts/FriskIcons.ttf and lib/src/ui/icons.dart from icons.txt.
pip install fonttools skia-pathops"""

import os
import re
import xml.etree.ElementTree as ET

import pathops
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import SVGPath, parse_path

HERE = os.path.dirname(os.path.abspath(__file__))
UPEM, SCALE = 960, 40  # 24 units of the drawing
WIDTH = 1.8
# also drawn with thicker lines, for small round buttons
BOLD = {"plus": 2.6, "minus": 2.6, "check": 3.0}


def shape(e):
    """One SVG shape as a path."""
    p = pathops.Path()
    pen = p.getPen()
    n = lambda k, d=0.0: float(e.get(k, d))
    if e.tag == "path":
        parse_path(e.get("d"), pen)
    elif e.tag == "circle":
        x, y, r = n("cx"), n("cy"), n("r")
        parse_path(f"M{x - r} {y}a{r} {r} 0 1 1 {2 * r} 0a{r} {r} 0 1 1 {-2 * r} 0z", pen)
    elif e.tag == "rect":
        x, y, w, h, r = n("x"), n("y"), n("width"), n("height"), n("rx")
        parse_path(
            f"M{x + r} {y}h{w - 2 * r}a{r} {r} 0 0 1 {r} {r}v{h - 2 * r}a{r} {r} 0 0 1 {-r} {r}"
            f"h{-(w - 2 * r)}a{r} {r} 0 0 1 {-r} {-r}v{-(h - 2 * r)}a{r} {r} 0 0 1 {r} {-r}z",
            pen,
        )
    else:
        raise SystemExit(f"unknown shape {e.tag}")
    return p


def glyph(shapes, width):
    whole = pathops.Path()
    for e in ET.fromstring(f"<svg>{shapes}</svg>"):
        p = shape(e)
        if e.get("class") != "fill":
            p.stroke(width, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
        p.convertConicsToQuads()
        p.simplify(fix_winding=True)
        whole = pathops.op(whole, p, pathops.PathOp.UNION, fix_winding=True)
    tt = TTGlyphPen(None)
    # the drawing's y points down, a font's up
    whole.draw(TransformPen(Cu2QuPen(tt, 0.6, reverse_direction=True), (SCALE, 0, 0, -SCALE, 0, 24 * SCALE)))
    return tt.glyph()


icons = []
for line in open(os.path.join(HERE, "icons.txt")):
    if line.strip() and not line.startswith("#"):
        name, shapes = line.rstrip("\n").split("\t")
        icons.append((name, glyph(shapes, WIDTH)))
        if name in BOLD:
            icons.append((name + "-bold", glyph(shapes, BOLD[name])))

names = [".notdef", *(n for n, _ in icons)]
fb = FontBuilder(UPEM, isTTF=True)
fb.setupGlyphOrder(names)
# new icons go last in icons.txt, so the others keep their numbers
fb.setupCharacterMap({0xE000 + i: n for i, (n, _) in enumerate(icons)})
fb.setupGlyf({".notdef": TTGlyphPen(None).glyph(), **dict(icons)})
# the second number is the room to the left of the drawing: with another one there, the
# icon is drawn that much beside its place
glyf = fb.font["glyf"]
fb.setupHorizontalMetrics({n: (UPEM, getattr(glyf[n], "xMin", 0)) for n in names})
fb.setupHorizontalHeader(ascent=UPEM, descent=0)
fb.setupNameTable({"familyName": "FriskIcons", "styleName": "Regular"})
fb.setupOS2(sTypoAscender=UPEM, sTypoDescender=0, usWinAscent=UPEM, usWinDescent=0)
fb.setupPost()
fb.font["head"].created = fb.font["head"].modified = 0
fb.font.recalcTimestamp = False
fb.save(os.path.join(HERE, "../assets/fonts/FriskIcons.ttf"))

camel = lambda s: re.sub(r"-(.)", lambda m: m[1].upper(), s)
directional = {"arrow-left", "arrow-right", "chevron-left", "chevron-right", "undo"}
with open(os.path.join(HERE, "../lib/src/ui/icons.dart"), "w") as f:
    f.write("// Made by art/make-font.py from art/icons.txt; don't edit.\n\n")
    f.write("import 'package:flutter/widgets.dart';\n\n/// The app's icons, Food's and a few more in the same style.\n")
    f.write("abstract final class Ic {\n")
    for i, (n, _) in enumerate(icons):
        d = ", matchTextDirection: true" if n in directional else ""
        f.write(f"  static const {camel(n)} = IconData({hex(0xE000 + i)}, fontFamily: 'FriskIcons'{d});\n")
    f.write("}\n")
print(len(icons), "icons")
