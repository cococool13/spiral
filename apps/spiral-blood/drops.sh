#!/bin/sh
# drops.sh FOLDER OUT: opens every resume in FOLDER in the real window and scores what was read.
set -e
cd "$(dirname "$0")"
blood check
blood build trial.main --release -o build/trial-app
mkdir -p "$2"
ONLY=resume TRIAL="$2" DROPS="$1" timeout 600 ./build/trial-app > "$2/log.txt"
grep -E "REFUSED|not written" "$2/log.txt" || true
tail -1 "$2/log.txt"
python3 bench/read/score.py "$1" "$2"
