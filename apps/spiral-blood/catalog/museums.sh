#!/bin/sh
# The museums and observatories, from their lists to the shelf. Goes on from where it was, every time.
#
#     catalog/museums.sh bring [SOURCE...]   lists and fetches, until done or stopped with Control-C; all of them if none is named
#     catalog/museums.sh pack                looks at what has come, and packs it with Commons into build/catalog/shelf.bin
#     catalog/museums.sh count               what each source has brought so far
#
# COMMONS is the build/catalog that look.py fills from Commons, only read here; its venv runs everything.
# Never run two of `bring` for one source: each source is asked by one lister and one fetcher, as PACE in sources.py says.
set -e
cd "$(dirname "$0")/.."
C=build/catalog; COMMONS=${COMMONS:-$PWD/$C}; P=$COMMONS/venv/bin/python; do=$1; shift || true
mkdir -p $C/list $C/raw $C/dl

given() {  # what a lister reads besides the source itself
    case $1 in
    nga) for f in published_images objects; do [ -s $C/dl/$f.csv ] || curl -fsSL -o $C/dl/$f.csv https://raw.githubusercontent.com/NationalGalleryOfArt/opendata/main/data/$f.csv; done; echo $C/dl/published_images.csv $C/dl/objects.csv ;;
    met) [ -s $C/dl/MetObjects.csv ] || curl -fsSL -o $C/dl/MetObjects.csv https://media.githubusercontent.com/media/metmuseum/openaccess/master/MetObjects.csv; echo $C/dl/MetObjects.csv ;;
    getty) [ -s $C/dl/getty.json ] || curl -fsS -H 'Accept: application/sparql-results+json' --data-urlencode query@catalog/getty.rq -o $C/dl/getty.json https://data.getty.edu/museum/collection/sparql; echo $C/dl/getty.json ;;
    fng) [ -s $C/dl/fng.json.gz ] || curl -fsSL -H 'Accept-Encoding: gzip' -o $C/dl/fng.json.gz https://kokoelma.kansallisgalleria.fi/api/v1/objects; echo $C/dl/fng.json.gz ;;
    esac
}

run() { "$@" & echo $! >> $C/list/pids; wait $!; }

bring() {
    lister=; if [ ! -e $C/list/$1.done ]; then
        what=$(given $1); (run $P catalog/museums.py $C/list/$1.jsonl $1 $what >> $C/list/$1.log 2>&1 && touch $C/list/$1.done) &
        lister=$!; sleep 60
    fi
    while :; do
        # Asked before fetching, so that what the lister wrote last is fetched too.
        on=0; [ -n "$lister" ] && kill -0 $lister 2>/dev/null && on=1
        [ ! -e $C/list/$1.jsonl ] || run $P catalog/bring.py $C/raw $C/list/$1.jsonl
        [ $on = 1 ] || break; sleep 60
    done
}

case $do in
bring)
    : > $C/list/pids; trap 'kill $(cat $C/list/pids) $(jobs -p) 2>/dev/null; exit 130' INT TERM
    for s in ${@:-nga met getty ycba esa eso fng}; do bring $s & done; wait ;;
pack)
    [ $C/reads -nt catalog/reads.swift ] || swiftc -O catalog/reads.swift -o $C/reads
    t=$(mktemp -d); touch $C/raw/words.tsv; cut -f1 $C/raw/words.tsv | sort > $t/read
    ls $C/raw | grep 'jpg$' | sed "s|^|$C/raw/|" | sort | comm -23 - $t/read > $t/new
    for k in 0 1 2; do awk "NR%3==$k" $t/new | $C/reads > $t/w$k & done; wait; cat $t/w? >> $C/raw/words.tsv; rm -r $t
    cat $C/list/*.jsonl > $C/list/all.txt
    $P catalog/look.py $C/list/all.txt $C/look-museums $COMMONS/beauty.npz --raw $C/raw
    # Commons and these side by side, as links: two lookers never write into one folder.
    rm -f $C/both/*.npz; mkdir -p $C/both/small $C/both/copies
    for f in $COMMONS/look/[0-9]*.npz; do ln -s $f $C/both/; done
    n=90000; for f in $C/look-museums/[0-9]*.npz; do ln -s $PWD/$f $C/both/$n.npz; n=$((n+1)); done
    $P - $PWD/$C/both $COMMONS/look $PWD/$C/look-museums <<'PY'
import os, sys
both, *folders = sys.argv[1:]
for d in ("small", "copies"):
    here = set(os.listdir(f"{both}/{d}"))
    for f in folders:
        for name in set(os.listdir(f"{f}/{d}")) - here: os.symlink(f"{f}/{d}/{name}", f"{both}/{d}/{name}")
PY
    [ -e $C/fit.npz ] || cp $COMMONS/fit.npz $C/fit.npz
    $P catalog/fit.py $C/both $COMMONS/beauty.npz $C/fit.npz
    lists=; for f in some featured commons best themes wanted asked seek; do lists="$lists $COMMONS/$f.jsonl"; done
    $P catalog/pack.py $C/both $COMMONS/words.bin.way.npz $COMMONS/beauty.npz $C/fit.npz $C/both/copies $C/groups $C/shelf.bin $lists $C/list/*.jsonl ;;
count) for f in $C/list/*.jsonl; do s=$(basename $f .jsonl); echo "$s: $(wc -l < $f) listed$([ -e $C/list/$s.done ] && echo ', all of them')"; done; echo "$(ls $C/raw | grep -c 'jpg$') fetched" ;;
*) sed -n 2,9p "$0"; exit 2 ;;
esac
