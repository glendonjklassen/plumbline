#!/bin/sh
set -eu
other=${1:?usage: caddyfile.sh <other box IPv4>}
dir=$(dirname "$(realpath "$0")")
awk '
  /^  - path: \/etc\/caddy\/Caddyfile$/ { in_file = 1; next }
  in_file && /^    content: \|$/ { in_block = 1; next }
  in_block && /^runcmd:/ { exit }
  in_block { sub(/^      /, ""); print }
' "$dir/cloud-init.yaml" |
  sed -e 's/^:80 {$/plumblinebible.org, www.plumblinebible.org, plumblinebible.ch, www.plumblinebible.ch {/' \
      -e "s/<other box IPv4>/$other/"
