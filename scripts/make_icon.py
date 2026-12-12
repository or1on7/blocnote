#!/usr/bin/env python3
"""Génère l'icône PNG de BlocNote (256x256) dans resources/icons/blocnote.png."""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

SIZE = 256
OUT = Path(__file__).resolve().parent.parent / "resources" / "icons" / "blocnote.png"

img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle([8, 8, SIZE - 8, SIZE - 8], radius=48, fill=(36, 99, 235, 255))

font = None
for candidate in (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
):
    if Path(candidate).exists():
        font = ImageFont.truetype(candidate, 150)
        break
if font is None:
    try:
        font = ImageFont.load_default(size=150)
    except TypeError:
        font = ImageFont.load_default()

d.text((SIZE // 2, SIZE // 2 + 6), "B", fill=(255, 255, 255, 255), font=font, anchor="mm")

OUT.parent.mkdir(parents=True, exist_ok=True)
img.save(OUT)
print(f"icône écrite : {OUT}")
