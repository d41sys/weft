from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString

widths = {
    ".notdef": 500, "space": 250, "a": 500, "b": 500, "f": 400, "i": 300, "A": 700,
    "zero": 600, "one": 300, "a.sc": 600, "f_i": 650, "one.tf": 600,
    "b.ss01": 800, "b.ss02": 900, "a_b": 900,
}
order = list(widths)
cmap = {0x20: "space", 0x61: "a", 0x62: "b", 0x66: "f", 0x69: "i", 0x41: "A", 0x30: "zero", 0x31: "one"}

def box(w, h):
    pen = TTGlyphPen(None)
    if w > 0:
        m = 40
        pen.moveTo((m, 0)); pen.lineTo((m, h)); pen.lineTo((w - m, h)); pen.lineTo((w - m, 0)); pen.closePath()
    return pen.glyph()

heights = {"a.sc": 480, "A": 700, "b.ss01": 600, "b.ss02": 760, "a_b": 700, "f_i": 720}
glyphs = {n: box(0 if n == "space" else widths[n], heights.get(n, 600)) for n in order}

fb = FontBuilder(1000, isTTF=True)
fb.setupGlyphOrder(order)
fb.setupCharacterMap(cmap)
fb.setupGlyf(glyphs)
fb.setupHorizontalMetrics({n: (widths[n], 40) for n in order})
fb.setupHorizontalHeader(ascent=800, descent=-200)
fb.setupNameTable({"familyName": "Weft Features", "styleName": "Regular", "psName": "WeftFeatures-Regular", "fullName": "Weft Features Regular", "uniqueFontIdentifier": "WeftFeatures-Regular"})
fb.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
fb.setupPost()
addOpenTypeFeaturesFromString(fb.font, """
languagesystem DFLT dflt;
languagesystem latn dflt;
feature liga { sub f i by f_i; } liga;
feature dlig { sub a b by a_b; } dlig;
feature smcp { sub a by a.sc; } smcp;
feature c2sc { sub A by a.sc; } c2sc;
feature tnum { sub one by one.tf; } tnum;
feature ss01 { sub b by b.ss01; } ss01;
feature ss02 { sub b by b.ss02; } ss02;
""")
fb.save("features.ttf")
