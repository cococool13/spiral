"""Decides which career goes in which layout: python plan.py FIRST-60 PUBLISHED-ROWS HIDDEN-FOLDER OPEN-PLAN HIDDEN-PLAN

or, for a set of nothing but its own careers and layouts, in FOLDER/source: python plan.py FOLDER SIZE SEED

Both sets have the same mix. The hidden one takes a fifth of the published files by a seeded shuffle, only careers that
were held back, and six times in ten a layout that was held back too."""
import json
import random
import sys
from collections import Counter, defaultdict
from pathlib import Path

import build

MIX = {"two-column": 26, "scan": 13, "word": 22, "plain-text": 10, "single-column": 29}  # of every hundred
SCANS = ["flatbed", "fax", "copy", "low", "photo", "sideways"]


def fill(rows, published, careers, mine, others, size, rng, seed):
    """Adds rows until the set has its mix."""
    have = Counter(r["layout_kind"] for r in rows)
    new = [dict(r) for r in published]
    have.update(r["layout_kind"] for r in new)
    used = Counter(r["career"] for r in rows)
    people = {c: 2 if kind == "long" else 1 for c, kind in careers.items()}  # long careers come up twice as often
    pairs = {(r["career"], r["layout"]) for r in rows}
    decks = defaultdict(list)

    def deal(kind, held):
        if not decks[kind, held]:
            pool = mine if held else others
            names = [n for n, s in pool.items() if (s["kind"] in ("single-column", "two-column") and n != "h-tiny" if kind == "scan" else s["kind"] == kind)]
            decks[kind, held] = rng.sample(names, len(names))
        return decks[kind, held].pop()
    quota = {kind: share * size // 100 for kind, share in MIX.items()}
    for kind in sorted(MIX, key=lambda k: -(MIX[k] * size % 100))[:size - sum(quota.values())]:
        quota[kind] += 1
    for kind in MIX:
        for i in range(quota[kind] - have[kind]):
            layout = deal(kind, bool(mine) and (not others or i % 10 < 6))
            long = {**mine, **others}[layout].get("long")  # a layout for people with many pages to fill
            fresh = [c for c in people if (c, layout) not in pairs and (not long or careers[c] == "long")]
            least = min(used[c] / people[c] for c in fresh)
            career = rng.choice([c for c in fresh if used[c] / people[c] == least])
            new.append(dict(career=career, layout=layout, scan=SCANS[i % 6] if kind == "scan" else None, layout_kind=kind, whole=not used[career]))
            used[career] += 1
            pairs.add((career, layout))
    rng.shuffle(new)
    for i, r in enumerate(new, len(rows) + 1):
        r.update(id=f"{i:03}", seed=seed + i)
    return rows + new


def own(folder, size, seed):
    usual, everything = build.layouts(), build.layouts(folder / "source")
    mine = {n: s for n, s in everything.items() if n not in usual}
    people = {c["id"]: c["kind"] for c in build.careers([folder / "source" / "careers"]).values()}
    (folder / "source" / "plan.json").write_text(json.dumps(fill([], [], people, mine, {}, size, random.Random(seed), seed), indent=0, ensure_ascii=False))


def main():
    if len(sys.argv) == 4:
        return own(Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3]))
    first, published, hidden = json.loads(Path(sys.argv[1]).read_text()), json.loads(Path(sys.argv[2]).read_text()), Path(sys.argv[3])
    rng = random.Random("spiral-resumes-500")
    usual, everything = build.layouts(), build.layouts(hidden / "source")
    held = {n: s for n, s in everything.items() if n not in usual}
    for r in first:
        r["layout_kind"] = "scan" if r.get("scan") else usual[r["layout"]]["kind"]
    lines = {r["name"]: {b["text"] for e in json.loads(Path(r["from"]).with_suffix(".json").read_text())["experience"] for b in e["bullets"]} for r in published}
    alone = {n for n, a in lines.items() if not any(a & b for m, b in lines.items() if m != n)}  # one sample career in two templates stays on one side
    away = []
    for kind in MIX:
        some = [r for r in published if r["layout_kind"] == kind]
        away += rng.sample([r for r in some if r["name"] in alone], round(len(some) / 5))
    names = {r["name"] for r in away}
    ours, theirs = ({c["id"]: c["kind"] for c in build.careers([d / "careers"]).values()} for d in (build.HERE, hidden / "source"))
    Path(sys.argv[4]).write_text(json.dumps(fill(first, [r for r in published if r["name"] not in names], ours, {}, usual, 400, rng, 1000), indent=0, ensure_ascii=False))
    Path(sys.argv[5]).write_text(json.dumps(fill([], away, theirs, held, usual, 100, rng, 7000), indent=0, ensure_ascii=False))


if __name__ == "__main__":
    main()
