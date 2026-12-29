#!/bin/sh
# One visit in the real window: first run, gallery, set, undo, resume, Settings. Screenshots land in build/trial.
set -e
cd "$(dirname "$0")"
node brand.mjs
blood check
blood build trial.main -o build/trial-app
rm -rf build/trial && mkdir -p build/trial
TRIAL="$PWD/build/trial" timeout 90 ./build/trial-app
