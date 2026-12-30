#!/usr/bin/env python3
"""Makes ios/Widgets/Until.ttf: a font for a clock that counts down, in which every text is a
solid block except "0:00", which is nothing. Used as a mask it shows something until a time and
then no more, by itself: iOS lets a locked phone change nothing but its clocks (FriskWidgets.swift).
pip install fonttools uharfbuzz"""

import os

import uharfbuzz as hb
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../ios/Widgets/Until.ttf")
UPEM = 1000
DIGITS = "zero one two three four five six seven eight nine".split()
SIGNS = {
    " ": "space", ":": "colon", ".": "period", ",": "comma", "-": "hyphen", "\u2013": "endash",
    "\u2014": "emdash", "\u2012": "figuredash", "\u2212": "minus", "\u00a0": "nbspace", "\u202f": "nnbspace",
}


def block():
    pen = TTGlyphPen(None)
    # a little over the edge, so that two leave no gap
    pen.moveTo((-60, -200))
    pen.lineTo((-60, 1200))
    pen.lineTo((1060, 1200))
    pen.lineTo((1060, -200))
    pen.closePath()
    return pen.glyph()


names = [".notdef", *DIGITS, *SIGNS.values(), "over"]
font = FontBuilder(UPEM, isTTF=True)
font.setupGlyphOrder(names)
font.setupCharacterMap({**{ord(str(i)): n for i, n in enumerate(DIGITS)}, **{ord(c): n for c, n in SIGNS.items()}})
font.setupGlyf({n: TTGlyphPen(None).glyph() if n == "over" else block() for n in names})
font.setupHorizontalMetrics({n: (UPEM, 0 if n == "over" else -60) for n in names})
font.setupHorizontalHeader(ascent=UPEM, descent=0)
font.setupNameTable({"familyName": "FriskUntil", "styleName": "Regular", "psName": "FriskUntil"})
font.setupOS2(sTypoAscender=UPEM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=UPEM, usWinDescent=0)
font.setupPost()
# not the end of "10:00" or "1:00:00"
addOpenTypeFeaturesFromString(
    font.font,
    """
    languagesystem DFLT dflt;
    languagesystem latn dflt;
    @any = [zero one two three four five six seven eight nine colon period];
    @sep = [colon period];
    lookup gone { sub zero colon zero zero by over; sub zero period zero zero by over; } gone;
    lookup end {
      ignore sub @any zero' @sep' zero' zero';
      ignore sub zero' @sep' zero' zero' @any;
      sub zero' lookup gone @sep' zero' zero';
    } end;
    feature rlig { lookup end; } rlig;
    feature liga { lookup end; } liga;
    """,
)
font.save(OUT)

shaped = hb.Font(hb.Face(open(OUT, "rb").read()))


def drawn(text):
    b = hb.Buffer()
    b.add_str(text)
    b.guess_segment_properties()
    hb.shape(shaped, b)
    return [shaped.glyph_to_string(g.codepoint) for g in b.glyph_infos]


for text in ("0:00", "0.00"):
    assert drawn(text) == ["over"], (text, drawn(text))
for text in ("0:01", "0:10", "10:00", "1:00:00", "0:00:01", "20:00", "0:20", "1:00", "12:32", "0:--", "\u2013:\u2013\u2013"):
    assert "over" not in drawn(text), (text, drawn(text))
print("made", os.path.getsize(OUT), "bytes")
