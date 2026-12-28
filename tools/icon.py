"""Baut das App-Symbol aus der Pixelkatze `app/src/assets/cat-sitting.png`. Braucht Pillow und `npm ci` in app/.

  python3 tools/icon.py
"""
import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "app/src-tauri/icons"
SCALE = 4  # ganzzahlig, damit jedes Pixel der Zeichnung gleich groß bleibt

art = Image.open(ROOT / "app/src/assets/cat-sitting.png").convert("RGB")
ground = art.getpixel((0, 0))
cat = art.crop(ImageChops.difference(art, Image.new("RGB", art.size, ground)).getbbox())
cat = cat.resize((cat.width * SCALE, cat.height * SCALE), Image.NEAREST)

tile = Image.new("RGB", (1024, 1024), ground)
tile.paste(cat, ((1024 - cat.width) // 2, (1024 - cat.height) // 2))
# Kachel von 824 Punkten mit runden Ecken, wie Apple sie für Symbole vorsieht.
mask = Image.new("L", (4096, 4096))
ImageDraw.Draw(mask).rounded_rectangle([400, 400, 3696, 3696], 744, fill=255)
tile.putalpha(mask.resize((1024, 1024), Image.LANCZOS))
tile.save(ICONS / "icon-1024.png", optimize=True)

with tempfile.TemporaryDirectory() as out:
    subprocess.run(["npx", "tauri", "icon", ICONS / "icon-1024.png", "-o", out], cwd=ROOT / "app", check=True, capture_output=True)
    for name in ["32x32.png", "128x128.png", "128x128@2x.png", "icon.icns", "icon.ico"]:
        shutil.copy(Path(out) / name, ICONS / name)
