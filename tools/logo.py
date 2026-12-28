"""Setzt die Logos aus den Pixelkatzen `app/src/assets/cat-*.png` und einer eigenen Pixelschrift. Braucht Pillow.

  python3 tools/logo.py

`logo-*.png` in app/src/assets: Katze über dem Schriftzug, zwei Posen auf derselben Fläche, damit die Startseite sie
ohne Sprung tauscht. `docs/logo.png` (Schriftzug daneben) und `docs/logo-hoch.png` für Kopfzeilen, Folien, Deckblätter.
"""
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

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
