#!/bin/sh
# Resume alone in the real window. Screenshots land in build/room.
set -e
cd "$(dirname "$0")"
blood check
blood build trial.main --release -o build/trial-app
rm -rf build/room && mkdir -p build/room
ONLY=resume TRIAL="$PWD/build/room" timeout 60 ./build/trial-app
