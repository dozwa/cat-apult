"""Setzt die Logos aus den Pixelkatzen `app/src/assets/cat-*.png` und einer eigenen Pixelschrift. Braucht Pillow.

  python3 tools/logo.py

`logo-*.png` in app/src/assets: Katze über dem Schriftzug, zwei Posen auf derselben Fläche, damit die Startseite sie
ohne Sprung tauscht. `docs/logo.png` (Schriftzug daneben) und `docs/logo-hoch.png` für Kopfzeilen, Folien, Deckblätter.
`docs/abzeichen.png`: Wappen auf durchsichtigem Grund, für Aufkleber und Urkunden. In der App (`badge.png`) bekommt es,
wer alle fünf Stufen abgeschlossen hat.
"""
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "app/src/assets"
GROUND, CREAM, ORANGE, RUST = (29, 30, 35), (242, 217, 172), (218, 152, 82), (172, 90, 58)
CELL = 2  # Ein Punkt der Schrift ist so groß wie ein Punkt im Fell.

GLYPHS = {
    "C": ".######.|########|###..###|###.....|###.....|###.....|###.....|###.....|###..###|########|.######.",
    "A": ".######.|########|###..###|###..###|###..###|########|########|###..###|###..###|###..###|###..###",
    "T": "########|########|########" + 8 * "|..####..",
    "P": "#######.|########|###..###|###..###|###..###|########|#######.|###.....|###.....|###.....|###.....",
    "U": "###..###|###..###|###..###|###..###|###..###|###..###|###..###|###..###|###..###|########|.######.",
    "L": 8 * "###....|" + "#######|#######|#######",
    "6": ".######.|########|###.....|###.....|#######.|########|###..###|###..###|###..###|########|.######.",
    "σ": ".........|.........|.........|.########|#########|###.###..|###..###.|###..###.|###..###.|########.|.######..",
    ":": "...|...|###|###|###|...|...|###|###|###|...",
}


def word(text, scale=1):
    """Schriftzug auf durchsichtigem Grund. Der Doppelpunkt trägt die Farbe der Katze."""
    rows = [GLYPHS[c].split("|") for c in text]
    width = sum(len(r[0]) for r in rows) + 2 * (len(rows) - 1)
    art = Image.new("RGBA", (width, 11))
    x = 0
    for c, r in zip(text, rows):
        for y, line in enumerate(r):
            for dx, dot in enumerate(line):
                if dot == "#":
                    art.putpixel((x + dx, y), (ORANGE if c == ":" else CREAM) + (255,))
        x += len(r[0]) + 2
    return art.resize((width * CELL * scale, 11 * CELL * scale), Image.NEAREST)


def put(canvas, art, x, y):
    canvas.paste(art, (x, y), art)


def rule(canvas, center, y, half):
    """Zierlinie mit Punkten an den Enden."""
    d = ImageDraw.Draw(canvas)
    d.rectangle([center - half, y, center + half - 1, y + CELL - 1], fill=RUST)
    for x in (center - half - 3 * CELL, center + half + 2 * CELL):
        d.rectangle([x, y, x + CELL - 1, y + CELL - 1], fill=RUST)


cats = {pose: Image.open(ASSETS / f"cat-{pose}.png").convert("RGB") for pose in ("sitting", "launching")}
BOARD = (20, 189)  # linkes und rechtes Ende des Bretts in beiden Bildern
name = word("CAT:APULT")

for pose, cat in cats.items():
    w, h = 236, 184 + 44
    logo = Image.new("RGB", (w, h), GROUND)
    logo.paste(cat, (w // 2 - sum(BOARD) // 2, 0))
    put(logo, name, (w - name.width) // 2, 188)
    rule(logo, w // 2, 218, 44)
    logo.save(ASSETS / f"logo-{pose}.png", optimize=True)
    if pose == "sitting":
        page = Image.new("RGB", (w + 24, h + 20), GROUND)
        page.paste(logo, (12, 12))
        page.resize((page.width * 6, page.height * 6), Image.NEAREST).save(ROOT / "docs/logo-hoch.png", optimize=True)

sitting = cats["sitting"]
box = ImageChops.difference(sitting, Image.new("RGB", sitting.size, GROUND)).getbbox()
cat = sitting.crop(box)
first, second = word("CAT:", 2), word("APULT", 2)
wide = Image.new("RGB", (24 + cat.width + 20 + max(first.width, second.width) + 24, cat.height + 40), GROUND)
wide.paste(cat, (24, 20))
x, y = 24 + cat.width + 20, 20 + cat.height - 2 * first.height - 12 - 16
put(wide, first, x, y)
put(wide, second, x, y + first.height + 12)
ImageDraw.Draw(wide).rectangle([x, 20 + cat.height - CELL * 2, x + second.width - 1, 20 + cat.height - 1], fill=RUST)
wide.resize((wide.width * 4, wide.height * 4), Image.NEAREST).save(ROOT / "docs/logo.png", optimize=True)


# ---------------------------------------------------------------- Abzeichen, gerechnet in Punkten der Schrift

SMALL = {
    "D": "####.|#...#|#...#|#...#|#...#|#...#|####.", "M": "#...#|##.##|#.#.#|#.#.#|#...#|#...#|#...#",
    "A": ".###.|#...#|#...#|#####|#...#|#...#|#...#", "I": "###|.#.|.#.|.#.|.#.|.#.|###", "C": ".####|#....|#....|#....|#....|#....|.####",
}
SAND = (200, 158, 112)
W, H, MID = 136, 170, 68


def shield(inset):
    """Fläche des Wappens, um `inset` Punkte nach innen gerückt."""
    mask = Image.new("L", (W, H))
    for y in range(H):
        for x in range(W):
            side = abs(x + 0.5 - MID)
            top = 8 + 16 * (min(side, 54) / 54) ** 0.75
            half = 54 if y < 90 else 54 * (1 - ((y - 90) / 74) ** 2.3) if y < 164 else 0
            if y >= top and side < half:
                mask.putpixel((x, y), 255)
    for _ in range(inset):
        mask = mask.filter(ImageFilter.MinFilter(3))
    return mask


def fill(canvas, mask, color):
    canvas.paste(color + (255,), (0, 0), mask)


def text(canvas, glyphs, words, center, y, color):
    rows, gap = [glyphs[c].split("|") for c in words], 1 if glyphs is SMALL else 2
    x = center - (sum(len(r[0]) for r in rows) + gap * (len(rows) - 1)) // 2
    for c, r in zip(words, rows):
        for dy, line in enumerate(r):
            for dx, dot in enumerate(line):
                if dot == "#":
                    canvas.putpixel((x + dx, y + dy), (RUST if c == ":" else color) + (255,))
        x += len(r[0]) + gap


badge = Image.new("RGBA", (W, H))
for inset, color in ((0, GROUND), (1, CREAM), (3, SAND), (4, GROUND), (6, RUST), (7, GROUND)):
    fill(badge, shield(inset), color)
text(badge, GLYPHS, "6σ", 46, 36, SAND)

# Banner: Enden hinter dem Band, tiefer gesetzt und mit Kerbe.
d = ImageDraw.Draw(badge)
TOP, BOTTOM = 112, 130
for sign in (-1, 1):
    at = lambda v: MID + sign * v - (1 if sign > 0 else 0)
    tail = [(at(46), TOP + 5), (at(66), TOP + 5), (at(60), TOP + 14), (at(66), BOTTOM + 5), (at(46), BOTTOM + 5)]
    d.polygon(tail, fill=SAND + (255,), outline=GROUND + (255,))
    d.polygon([(at(46), BOTTOM), (at(53), BOTTOM), (at(46), BOTTOM + 5)], fill=RUST + (255,))
d.rectangle([MID - 54, TOP - 1, MID + 53, BOTTOM + 1], fill=GROUND + (255,))
d.rectangle([MID - 53, TOP, MID + 52, BOTTOM], fill=CREAM + (255,))
d.rectangle([MID - 53, BOTTOM - 1, MID + 52, BOTTOM], fill=SAND + (255,))
text(badge, GLYPHS, "CAT:APULT", MID, TOP + 4, GROUND)
text(badge, SMALL, "DMAIC", MID, BOTTOM + 5, SAND)

# Die Katze steht auf dem Band, mit dunklem Rand, wo der Kopf den Rahmen überdeckt.
badge = badge.resize((W * CELL, H * CELL), Image.NEAREST)
framed = Image.new("RGB", (cat.width + 2, cat.height + 2), GROUND)
framed.paste(cat, (1, 1))
ImageDraw.floodfill(framed, (0, 0), (255, 0, 255))
outside = Image.new("RGB", framed.size, (255, 0, 255))
solid = ImageChops.difference(framed, outside).convert("L").point(lambda v: 255 if v else 0).crop((1, 1, cat.width + 1, cat.height + 1))
x, y = MID * CELL - 170 // 2, TOP * CELL - cat.height - CELL
rim = Image.new("L", badge.size)
rim.paste(solid, (x, y))
rim = rim.filter(ImageFilter.MaxFilter(2 * CELL + 1))
badge.paste(GROUND + (255,), (0, 0), rim)
badge.paste(cat, (x, y), solid)
badge = badge.crop(badge.getbbox())
badge.save(ASSETS / "badge.png", optimize=True)
badge.resize((badge.width * 6, badge.height * 6), Image.NEAREST).save(ROOT / "docs/abzeichen.png", optimize=True)
