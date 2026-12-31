"""Lays pictures out on numbered sheets, to judge by eye.

    sheet.py LOOK_FOLDER OUT.jpg ID...        numbers follow the order given
"""
import os, sys
from PIL import Image, ImageDraw, ImageOps

def sheet(folder, out, ids, across=10, w=192, h=120):
    s = Image.new("RGB", (across * w, (len(ids) + across - 1) // across * h)); d = ImageDraw.Draw(s)
    for n, i in enumerate(ids):
        at = (n % across * w, n // across * h); s.paste(ImageOps.fit(Image.open(f"{folder}/small/{i}.jpg"), (w - 2, h - 2)), at)
        d.rectangle((*at, at[0] + 26, at[1] + 13), fill="black"); d.text((at[0] + 2, at[1] + 1), str(n), fill="white")
    s.save(out, quality=85)

if __name__ == "__main__": sheet(sys.argv[1], sys.argv[2], sys.argv[3:])
