"""Turns a clean PDF into pictures of a page: scanned, faxed, copied or photographed. No text layer."""
import io
import math

import numpy as np
import pymupdf
from PIL import Image, ImageDraw, ImageFilter


def noise(a, rng, amount):
    return a + rng.normal(0, amount, a.shape[:2] + (1,) * (a.ndim - 2))


def shade(h, w, rng, depth):
    y, x = np.mgrid[0:h, 0:w]
    angle = rng.uniform(0, 2 * math.pi)
    t = (x / w - .5) * math.cos(angle) + (y / h - .5) * math.sin(angle)
    blob = np.exp(-(((x - rng.uniform(.2, .8) * w) / (.5 * w)) ** 2 + ((y - rng.uniform(.2, .8) * h) / (.5 * h)) ** 2))
    return 1 - depth * (.5 + t) - depth * .5 * (1 - blob)


def flatbed(im, rng):
    im = im.rotate(rng.uniform(-1.3, 1.3), Image.BICUBIC, expand=False, fillcolor=250).filter(ImageFilter.GaussianBlur(.6))
    return Image.fromarray(np.clip(noise(np.asarray(im, float) * .96, rng, 7), 0, 255).astype("uint8")), 62


def fax(im, rng):
    a = np.asarray(im.rotate(rng.uniform(-.8, .8), Image.BICUBIC, fillcolor=255).filter(ImageFilter.GaussianBlur(.5)), float)
    a = noise(a, rng, 22)
    specks = rng.random(a.shape) < .0006
    return Image.fromarray(np.where((a < 150) | specks, 0, 255).astype("uint8")).convert("1"), None


def copy(im, rng):
    w, h = im.size
    im = im.rotate(rng.uniform(-1.8, 1.8), Image.BICUBIC, fillcolor=235).filter(ImageFilter.GaussianBlur(.9))
    a = np.clip((np.asarray(im, float) - 60) * 1.45, 0, 255)
    for _ in range(3):
        a[:, int(rng.uniform(0, w - 3))] *= .8
    im = Image.fromarray(np.clip(noise(a, rng, 11), 0, 255).astype("uint8"))
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, int(w * .012), h), fill=35)
    d.rectangle((0, h - int(h * .006), w, h), fill=50)
    for y in (.25, .75):
        d.ellipse((w * .022, h * y, w * .022 + w * .02, h * y + w * .02), fill=30)
    return im, 45


def low(im, rng):
    return Image.fromarray(np.clip(noise(np.asarray(im.rotate(rng.uniform(-.6, .6), Image.BICUBIC, fillcolor=255), float), rng, 4), 0, 255).astype("uint8")), 30


def photo(im, rng):
    """A page on a desk under a lamp, a little askew and not quite square to the lens."""
    w, h = im.size
    pad = int(w * .06)
    W, H = w + 2 * pad, h + 2 * pad
    j = lambda: rng.uniform(-.55, .55) * pad
    corners = [(pad + j(), pad + j()), (pad + w + j(), pad + j()), (pad + w + j(), pad + h + j()), (pad + j(), pad + h + j())]
    m, v = [], []
    for (x, y), (u, z) in zip(corners, [(0, 0), (w, 0), (w, h), (0, h)]):
        m += [[x, y, 1, 0, 0, 0, -u * x, -u * y], [0, 0, 0, x, y, 1, -z * x, -z * y]]
        v += [u, z]
    k = np.linalg.solve(np.array(m, float), np.array(v, float))
    page = im.convert("RGB").transform((W, H), Image.PERSPECTIVE, k, Image.BICUBIC)
    mask = Image.new("L", im.size, 255).transform((W, H), Image.PERSPECTIVE, k, Image.BICUBIC)
    desk = np.ones((H, W, 3)) * np.array([[(96, 70, 50), (60, 64, 70), (150, 140, 128)][int(rng.integers(3))]], float)
    desk += rng.normal(0, 6, (H, W, 1)) + 6 * np.sin(np.mgrid[0:H, 0:W][0] / 9)[..., None]
    keep = np.asarray(mask, float)[..., None] / 255
    a = np.asarray(page, float) * np.array([1, .975, .91]) * keep + desk * (1 - keep)
    a *= shade(H, W, rng, .38)[..., None]
    im = Image.fromarray(np.clip(noise(a, rng, 5), 0, 255).astype("uint8")).filter(ImageFilter.GaussianBlur(.7))
    return im, 55


PROFILES = {"flatbed": (flatbed, 200, "L"), "fax": (fax, 204, "L"), "copy": (copy, 180, "L"), "low": (low, 120, "L"), "photo": (photo, 190, "RGB"), "sideways": (flatbed, 170, "L")}


def scan(source, target, profile, seed):
    make, dpi, mode = PROFILES[profile]
    rng = np.random.default_rng(seed)
    out = pymupdf.open()
    with pymupdf.open(source) as d:
        for p in d:
            pix = p.get_pixmap(dpi=dpi)
            im = Image.frombytes("RGB", (pix.width, pix.height), pix.samples).convert(mode)
            im, quality = make(im, rng)
            size = im.width * 72 / dpi, im.height * 72 / dpi
            if profile == "sideways":  # stored on its side, with the page told to turn it back
                im, size = im.rotate(90, expand=True), size[::-1]
            buf = io.BytesIO()
            im.save(buf, "PNG") if quality is None else im.save(buf, "JPEG", quality=quality)
            page = out.new_page(width=size[0], height=size[1])
            page.insert_image(page.rect, stream=buf.getvalue())
            if profile == "sideways":
                page.set_rotation(90)
    out.save(target, deflate=True, garbage=3)
