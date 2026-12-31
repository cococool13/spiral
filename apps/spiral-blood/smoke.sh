#!/bin/sh
# One visit in the real app: first run, the band on the real desktop, resume, Settings. trial/visit.py
# moves the real pointer, so nobody may be at the Mac. SHELF holds words.bin and shelf.bin. Captures land in build/trial.
# While the Mac is locked, trial/behind.py uses the band from inside instead, with a stand-in for the desktop.
set -e
cd "$(dirname "$0")"
node brand.mjs
blood check
blood build trial.main -o build/trial-app
rm -rf build/trial && mkdir -p build/trial/data/catalog
cp "${SHELF:-build/catalog}"/words.bin "${SHELF:-build/catalog}"/shelf.bin build/trial/data/catalog/
python3 -I trial/visit.py build/trial-app "$PWD/build/trial"
