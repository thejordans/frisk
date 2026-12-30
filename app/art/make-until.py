#!/usr/bin/env python3
"""Makes ios/Widgets/Until.ttf: a font for a clock that counts down. 0 and the colon are nothing,
and every other digit is a block that covers all of the line, so the clock is solid until it is at
0:00 and then gone. Used as a mask it shows something until a time and then no more, by itself: iOS
lets a locked phone change nothing but its clocks (FriskWidgets.swift). It draws them a digit at a
time, so a rule for "0:00" as a whole (a ligature) doesn't work. pip install fonttools"""

import os

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../ios/Widgets/Until.ttf")
UPEM = 1000
# "10:00:00" is 8 signs
REACH = 9 * UPEM
EMPTY = {"0": "zero", ":": "colon", ".": "period", " ": "space"}
# a dimmed screen that is always on has dashes for the seconds
FULL = {**{str(i): f"d{i}" for i in range(1, 10)}, "-": "hyphen", "\u2013": "endash", "\u2012": "figuredash", "\u2212": "minus"}


def block():
    pen = TTGlyphPen(None)
    pen.moveTo((-REACH, -UPEM))
    pen.lineTo((-REACH, 2 * UPEM))
    pen.lineTo((REACH, 2 * UPEM))
    pen.lineTo((REACH, -UPEM))
    pen.closePath()
    return pen.glyph()


names = [".notdef", *EMPTY.values(), *FULL.values()]
font = FontBuilder(UPEM, isTTF=True)
font.setupGlyphOrder(names)
font.setupCharacterMap({ord(c): n for c, n in {**EMPTY, **FULL}.items()})
font.setupGlyf({n: block() if n in FULL.values() else TTGlyphPen(None).glyph() for n in names})
font.setupHorizontalMetrics({n: (UPEM, -REACH if n in FULL.values() else 0) for n in names})
font.setupHorizontalHeader(ascent=UPEM, descent=0)
font.setupNameTable({"familyName": "FriskUntil", "styleName": "Regular", "psName": "FriskUntil"})
font.setupOS2(sTypoAscender=UPEM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=UPEM, usWinDescent=0)
font.setupPost()
font.save(OUT)
print("made", os.path.getsize(OUT), "bytes")
