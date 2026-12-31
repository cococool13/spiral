"""Whether two pictures are the same work: two museums' photographs of one painting, or two copies of one file.

Vectors alone cannot tell: two scans of one Turner were 0.91 alike and two different galaxies 0.95. So one is laid
over the other as 32 by 32 greys, cut a little closer where that fits better, and then their fine detail is compared.
Any two sunsets pass the first step. Checked by eye on 150 pairs: of those at 0.67 or more in the second, all but
one were the same work or the same moment; that one was two prints on one kind of mount.
"""
import functools, itertools
import numpy as np
from PIL import Image

NEAR = 0.84    # how alike the vectors are of a pair worth laying over each other
LAID = 0.75
DETAIL = 0.67
TRIMS = (0.02, 0.04, 0.07)  # how much closer one may be cut than the other, on any side
SIDE, SLIDE = 64, 3         # detail is compared at this size, slid up to this far either way

BOXES = [(0, 0, 1, 1)] + [(l, t, 1 - r, 1 - b) for m in TRIMS for l, t, r, b in itertools.product((0, m), repeat=4) if l + t + r + b]

def part(image, box, n):
    w, h = image.size; return np.asarray(image.resize((n, n), Image.BOX, (box[0] * w, box[1] * h, box[2] * w, box[3] * h)), np.float32)

@functools.lru_cache(4096)
def grey(path):
    try: return Image.open(path).convert("L")
    except OSError: return None

@functools.lru_cache(4096)
def cuts(path):
    g = np.stack([part(grey(path), b, 32).ravel() for b in BOXES]); g -= g.mean(1, keepdims=True); return g / (np.linalg.norm(g, axis=1, keepdims=True) + 1e-6)

def detail(g, k=3):
    """What is left of `g` without its broad light and dark, and without letting a few bright points decide."""
    c = np.pad(np.pad(g, k, "edge").cumsum(0).cumsum(1), ((1, 0), (1, 0))); m = 2 * k + 1
    d = g - (c[m:, m:] - c[:-m, m:] - c[m:, :-m] + c[:-m, :-m]) / m / m; d -= d.mean(); s = d.std() + 1e-3
    return np.clip(d, -3 * s, 3 * s)

def fine(a, b, boxes):
    """How well the detail of `a`, cut as in `boxes`, matches that of `b`."""
    whole = detail(part(grey(b), BOXES[0], SIDE)); best = 0.0
    on = lambda d: (slice(max(0, d), SIDE + min(0, d)), slice(max(0, -d), SIDE + min(0, -d)))
    for box in boxes:
        f = detail(part(grey(a), box, SIDE))
        for down, right in itertools.product(range(-SLIDE, SLIDE + 1), repeat=2):
            (r, r2), (c, c2) = on(down), on(right); p, q = f[r, c], whole[r2, c2]
            best = max(best, float((p * q).sum() / np.sqrt((p * p).sum() * (q * q).sum() + 1e-6)))
    return best

def same(a, b):
    """`a` and `b` are paths."""
    if not grey(a) or not grey(b): return False
    x, y = cuts(a) @ cuts(b)[0], cuts(b) @ cuts(a)[0]
    if y.max() > x.max(): a, b, x = b, a, y
    return x.max() >= LAID and fine(a, b, [BOXES[n] for n in np.argsort(-x)[:6]]) >= DETAIL
