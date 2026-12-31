#!/bin/sh
set -eu
dir=$(dirname "$(realpath "$0")")
dist=${1:?usage: deploy.sh <dist> [wrangler deploy arguments]}
shift
"$dir/stage.sh" "$dist"
cd "$dir"
[ $# -gt 0 ] || set -- --env=
npx --yes wrangler@4.177.0 deploy --config wrangler.toml "$@"
