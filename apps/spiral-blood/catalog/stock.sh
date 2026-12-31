#!/bin/sh
# Puts what the app ships besides its code on our host as one file: the search model, the shelf, the first
# pictures and the painting. `stock.sha256` names it and goes in git, so `bundle.mjs` builds the same app from
# any checkout. Run `upload.py` first, then this, then commit `stock.sha256`. Older files stay for older commits.
set -eu
cd "$(dirname "$0")/.."
new=build/stock.new; rm -rf "$new"; mkdir -p "$new/catalog" "$new/paintings"
cp -R build/catalog/words.bin build/catalog/shelf.bin build/catalog/first "$new/catalog/"
cp -R build/sun/wheat-field "$new/paintings/"
COPYFILE_DISABLE=1 tar --no-mac-metadata --no-xattrs -czf build/stock.tgz -C "$new" catalog paintings
sum=$(shasum -a 256 build/stock.tgz | cut -d' ' -f1)
cf r2 objects put "stock-$sum.tgz" --file build/stock.tgz --content-type application/gzip --bucket-name spiral-pictures --quiet
curl -fsS "https://pictures.spiralcc.tech/stock-$sum.tgz" | shasum -a 256 | grep -q "^$sum" || { echo "the host does not give back what was sent" >&2; exit 1; }
echo "$sum" > catalog/stock.sha256
rm -rf "$new"
