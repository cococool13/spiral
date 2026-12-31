"""Packs our own small copies of the shelf's pictures into group files, for the app to fetch a group at a
time. `pack.py` calls it. Whoever serves the files sees a group's name, never a search or a picture.

SPGROUP1, u32 count, u32 length of the credits, then for every picture its id and its length as u32, the
credits as text, and the pictures themselves. A file's name is the first half of the SHA-256 of what is in
it, so it never changes: a new picture goes into a new file and an app with an older shelf still finds its
own. To take a picture down, delete its file here and on the host and pack again: the others in it move on.

Measured over 21,782 pictures and 87 searches with 60 or more answers: eight to a file brings a screenful
of ten in 2.9 files and 0.7 MB. Four take 3.9 files, sixteen 1.0 MB, and eight by chance 9.4 files and 2.2 MB.
"""
import glob, hashlib, os, struct
import numpy as np

SIZE = 8
FRONT = 600  # what the band opens on (MOST in strip/work.blood), kept together in its own order
NONE = 0xFFFFFFFF

NOTICE = """These files hold small copies of pictures from Wikimedia Commons, museums and observatories,
for the search in Spiral (https://spiralcc.tech). Each copy was made smaller and saved again as WebP. Of some paintings the
paper or canvas edge around them was left off. Nothing else was changed.

Every picture belongs to its maker and is shared under its own licence: CC0, public domain, CC BY or
CC BY-SA. Each group file starts with a list of its pictures: title, maker, licence, the licence's address and
the picture's own page. For pictures in files of their own, that list ends this notice. The licence of a picture covers its copy here too. Spiral adds no terms and claims
no rights. The makers do not endorse Spiral, and the pictures come without warranty.

CC BY      https://creativecommons.org/licenses/by/4.0/     (and /1.0/, /2.0/, /2.5/, /3.0/)
CC BY-SA   https://creativecommons.org/licenses/by-sa/4.0/  (and /1.0/, /2.0/, /2.5/, /3.0/)
CC0        https://creativecommons.org/publicdomain/zero/1.0/

Is one of these yours, and should it go? https://spiralcc.tech
"""

def read(path):
    """The pictures in a file: id and bytes."""
    b = open(path, "rb").read(); count, said = struct.unpack("<2I", b[8:16]); at = 16 + count * 8 + said; out = []
    for n in range(count): i, l = struct.unpack("<2I", b[16 + n * 8:24 + n * 8]); out.append((i, b[at:at + l])); at += l
    return out

def write(folder, ids, copies, credit):
    parts = [open(f"{copies}/{i}.webp", "rb").read() for i in ids]; said = "".join(credit(i) + "\n" for i in ids).encode()
    b = b"SPGROUP1" + struct.pack("<2I", len(ids), len(said)) + b"".join(struct.pack("<2I", i, len(p)) for i, p in zip(ids, parts)) + said + b"".join(parts)
    name = hashlib.sha256(b).hexdigest()[:32]
    with open(f"{folder}/{name}", "wb") as f: f.write(b)
    return name

def opening(makers, fits):
    """The band before any search, as strip/work.blood lays it out: best first, nobody's pictures close together."""
    left = [i for i in range(min(len(makers), FRONT * 3)) if fits[i]][:FRONT * 2]; out = []
    while left and len(out) < FRONT:
        near = {makers[i] for i in out[-8:]}; out.append(left.pop(next((n for n, i in enumerate(left) if makers[i] not in near), 0)))
    return out

def alike(todo, v):
    """The best picture left and those most like it, again and again. `todo` is best first."""
    v = v / np.linalg.norm(v, axis=1, keepdims=True); left = np.asarray(todo)
    while len(left):
        near = v[left] @ v[left[0]]; near[0] = 9; n = min(SIZE, len(left)); take = np.sort(np.argpartition(-near, n - 1)[:n])
        yield left[take].tolist(); left = np.delete(left, take)

def main(folder, copies, ids, v, front, credit):
    """Gives every picture with a copy a file. Returns the files' names and each picture's place among them."""
    os.makedirs(folder, exist_ok=True); home = {}
    with open(folder + "/NOTICE.txt", "w") as f: f.write(NOTICE)
    for path in glob.glob(folder + "/" + "[0-9a-f]" * 32):
        with open(path, "rb") as f: count = struct.unpack("<8xI4x", f.read(16))[0]; head = f.read(count * 8)
        for i, _ in struct.iter_unpack("<2I", head): home[i] = os.path.basename(path)
    old = len(home); there = lambda n: os.path.exists(f"{copies}/{ids[n]}.webp") and ids[n] not in home
    first = [n for n in front if there(n)]; mine = set(front); rest = [n for n in range(len(ids)) if n not in mine and there(n)]
    for some in [first[a:a + SIZE] for a in range(0, len(first), SIZE)] + list(alike(rest, v)):
        name = write(folder, [ids[n] for n in some], copies, credit); home.update((ids[n], name) for n in some)
    names = sorted({home[i] for i in ids if i in home}); at = {n: k for k, n in enumerate(names)}
    print(f"{len(names)} groups; {len(home) - old} pictures packed now, {sum(i not in home for i in ids)} without a copy yet")
    return names, [at[home[i]] if i in home else NONE for i in ids]
