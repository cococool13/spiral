"""Whether two pictures are the same work: two museums' photographs of one painting, or two copies of one file.

Vectors alone cannot tell. Two scans of one Turner were 0.91 alike and two different galaxies 0.95. Laid over
each other as 32 by 32 greys, the same work gives 0.91 or more and others 0.86 or less, with one exception in 420 pairs.
"""
import functools, itertools
import numpy as np
from PIL import Image

NEAR = 0.84  # how alike the vectors are of a pair worth laying over each other
SAME = 0.87
TRIMS = (0.02, 0.04, 0.07)  # how much closer one may be cut than the other, on any side

def flat(image, box):
    w, h = image.size; g = np.asarray(image.resize((32, 32), Image.BOX, (box[0] * w, box[1] * h, box[2] * w, box[3] * h)), np.float32)
    g = g - g.mean(); return g / (np.linalg.norm(g) + 1e-6)

BOXES = [(0, 0, 1, 1)] + [(l, t, 1 - r, 1 - b) for m in TRIMS for l, t, r, b in itertools.product((0, m), repeat=4) if l + t + r + b]

@functools.lru_cache(4096)
def grey(path):
    try: return Image.open(path).convert("L")
    except OSError: return None

@functools.lru_cache(4096)
def cuts(path): return np.stack([flat(grey(path), b).ravel() for b in BOXES])

def same(a, b):
    """`a` and `b` are paths."""
    if not grey(a) or not grey(b): return False
    one, other = cuts(a), cuts(b)
    return max(float((one @ other[0]).max()), float((other @ one[0]).max())) >= SAME
