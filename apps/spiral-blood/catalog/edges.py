"""Finds what is around a picture of a painting: canvas edge, mount, paper, wall. Museums photograph all of it.

`inside(image)` gives the part that is the picture, as left, top, right, bottom from 0 to 1, or nothing when no
clean part is left. It looks for what pictures of the world almost never have: a straight edge near a side
along that side's whole length, corners cut off by an arch or an oval, or one light, empty tone all round.
"""
import numpy as np

RIM = 0.01     # taken off every side where a source can cut: canvas edges are ragged

SIDE = 500     # how wide the small copies are that the numbers below are for
NEAR = 0.22    # how far in, as a part of the picture, an edge still belongs to what is around it
SHAVE = 0.07   # more than this off one side and it is not a rim but a mount
STEP = 7       # how much lighter or darker, of 255, the other side of an edge is
ALONG = 0.8    # how much of the side the edge has to run along

def edge(g):
    """How many rows from the top the innermost edge is that runs along the whole top, or 0."""
    deep = int(len(g) * NEAR); d = g[2:deep + 2] - g[:deep]  # over two rows, since small copies are soft
    run = np.maximum((d > STEP).mean(1), (d < -STEP).mean(1)); at = np.flatnonzero(run >= ALONG)
    return int(at[-1]) + 2 if len(at) else 0

def shut(g):
    """Whether the corners are cut off: flat, all alike, and not like the middle of the sides."""
    h, w = g.shape[:2]; k = max(6, int(min(h, w) * 0.035)); c = [g[y, x] for y in (slice(0, k), slice(h - k, h)) for x in (slice(0, k), slice(w - k, w))]
    def pair(a, b, side): return max(a.std(), b.std()) < 3.5 and abs(a.mean() - b.mean()) < 5 and abs(side.mean() - (a.mean() + b.mean()) / 2) > 12
    mid = slice(w // 2 - k, w // 2 + k); tall = slice(h // 2 - k, h // 2 + k)
    return pair(c[0], c[1], g[:k, mid]) or pair(c[2], c[3], g[h - k:, mid]) or pair(c[0], c[2], g[tall, :k]) or pair(c[1], c[3], g[tall, w - k:])

def bare(g):
    """Whether one light, empty tone goes all the way round: paper, or a studio's backdrop."""
    k = max(4, int(min(g.shape) * 0.03)); s = [g[:k], g[-k:], g[:, :k], g[:, -k:]]; m = [x.mean() for x in s]
    return min(m) > 85 and max(m) - min(m) < 22 and max(np.abs(np.diff(x[::2, ::2].reshape(-1))).mean() for x in s) < 5 and max(x.std() for x in s) < 14

def inside(image):
    g = np.asarray(image.convert("L"), np.float32); H, W = g.shape; t = b = l = r = 0
    # A rim round a mount round a picture: once more after each cut.
    for _ in range(4):
        h, w = g.shape; cut = edge(g), edge(g[::-1]), edge(g.T), edge(g.T[::-1])
        far = [x + y > SHAVE * n for x, y, n in zip(cut, (t, b, l, r), (H, H, W, W))]
        # One deep edge alone is a horizon, a shelf or a wall in the picture. Two are a mount.
        if sum(far) > 1: return None
        # A little more than the edge itself, which the small copy has blurred.
        cut = [0 if f or not x else x + 2 for x, f in zip(cut, far)]
        if not any(cut): break
        t, b, l, r = t + cut[0], b + cut[1], l + cut[2], r + cut[3]; g = g[cut[0]:h - cut[1], cut[2]:w - cut[3]]
    if shut(g) or bare(g): return None
    return l / W, t / H, 1 - r / W, 1 - b / H

def mounted(image):
    """Whether two sides across from each other are flat, alike and end in a straight line: a mount, or black bars."""
    g = np.asarray(image.convert("L"), np.float32)
    def pair(g):
        n = edge(g), edge(g[::-1])
        if min(n) < 4: return False
        a, b = g[1:max(3, n[0] - 3)], g[-max(3, n[1] - 3):-1]
        return max(a.std(), b.std()) < 6 and abs(a.mean() - b.mean()) < 8
    return bool(pair(g) or pair(g.T))

def rough(image):
    """Whether bare canvas or paper shows along two sides, in a strip too ragged for `inside` and about 1 wide in 100."""
    g = np.asarray(image.convert("L"), np.float32); part = []
    for x in (g, g[::-1], g.T, g.T[::-1]):
        n = max(3, round(len(x) * 0.008)); lighter = x[:2].mean(0) - x[2 * n + 2:3 * n + 2].mean(0)
        part.append((np.convolve(lighter, np.ones(7) / 7, "valid") > 9).mean())
    return sum(sorted(part)[2:]) > 1.2

def whole(image):
    """For pictures of space: whether it is one picture, and not panels side by side or one in a box."""
    g = np.asarray(image.convert("L"), np.float32)
    def line(g):
        d = g[1:] - g[:-1]; return bool((np.maximum((d > 4).mean(1), (d < -4).mean(1)) > 0.6).any())
    return not line(g) and not line(g.T)
