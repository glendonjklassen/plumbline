#!/bin/sh
set -eu
dir=$(dirname "$(realpath "$0")")
awk '
  /^  - path: \/etc\/caddy\/Caddyfile$/ { in_file = 1; next }
  in_file && /^    content: \|$/ { in_block = 1; next }
  in_block && /^runcmd:/ { exit }
  in_block { sub(/^      /, ""); print }
' "$dir/cloud-init.yaml" |
  sed 's/^:80 {$/plumblinebible.ch {/'
cat <<'END'

www.plumblinebible.ch {
    import security
    redir https://plumblinebible.ch{uri} 308
}
END
