#!/bin/sh
set -eu
dir=$(dirname "$(realpath "$0")")
dist=$(realpath "${1:?usage: stage.sh <dist> [site]}")
site=${2:-$dir/site}
archive_origin=${ARCHIVE_ORIGIN:-https://plumblinebible.ch}
max_bytes=$((25 * 1024 * 1024))

[ -f "$dist/index.html" ] || { echo "$dist: no index.html" >&2; exit 1; }

rm -rf "$site"
mkdir -p "$site"
cp -r "$dist/." "$site/"
rm -f "$site/CNAME" "$site/plumbline-site.tar.gz"

if [ -f "$site/archive.json" ]; then
  sed -i "s|\"path\":\"\\([^\":]*\\)\"|\"path\":\"$archive_origin/\\1\"|" "$site/archive.json"
  grep -q "\"path\":\"$archive_origin/" "$site/archive.json" ||
    { echo "archive.json: path not rewritten" >&2; exit 1; }
fi

"$dir/headers.sh" > "$site/_headers"

large=$(find "$site" -type f -size +"${max_bytes}c" -printf '%P\n')
[ -z "$large" ] || { echo "over Cloudflare's 25 MiB a file: $large" >&2; exit 1; }

echo "staged $(find "$site" -type f | wc -l) files in $site"
