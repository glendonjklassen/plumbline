#!/bin/sh
set -eu
dir=$(dirname "$(realpath "$0")")
"$dir/stage.sh" "${1:?usage: deploy.sh <dist>}"
cd "$dir"
npx --yes wrangler@4.177.0 deploy --config wrangler.toml --env=
