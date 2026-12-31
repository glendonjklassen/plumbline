#!/bin/sh
set -eu

origin=${1%/}
sums=${2:+$(realpath "$2")}
host=${origin#https://}
min_days=${MIN_CERT_DAYS:-14}

fail() { echo "::error::$*"; exit 1; }
expect_addrs=${EXPECT_ADDRS:-77.42.10.193 2a01:4f9:c015:c326::1}

backend=${BACKEND:-}
resolve=""
if [ -n "$backend" ]; then
  case $backend in
    *[!0-9.]*) backend=$(getent ahostsv4 "$backend" | awk 'NR==1{print $1}') ;;
  esac
  [ -n "$backend" ] || fail "BACKEND=$BACKEND: cannot resolve"
  resolve="--resolve $host:443:$backend --resolve www.$host:443:$backend"
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

addrs() {
  if command -v dig >/dev/null; then
    { dig +short A "$1"; dig +short AAAA "$1"; } | grep -E '^[0-9.]+$|:'
  else
    getent ahosts "$1" | awk '{print $1}'
  fi | sort -u | tr '\n' ' '
}

names="$host www.$host"
[ "${WWW:-yes}" != no ] || names=$host

if [ "$expect_addrs" != any ]; then
  want=$(printf '%s\n' $expect_addrs | sort -u | tr '\n' ' ')
  for name in $names; do
    got=$(addrs "$name")
    [ "$got" = "$want" ] || fail "$name: resolves to [${got% }], expected [${want% }]"
  done
fi

get() {
  for try in 1 2 3; do
    curl -fsS $resolve --max-time 30 -o "$tmp/$2" "$origin/$1" && return 0
    [ "$try" = 3 ] || sleep 10
  done
  fail "$origin/$1: no response"
}
get "" index.html

want_csp=$(sed -n 's/^ *Content-Security-Policy "\(.*\)"$/\1/p' "$(dirname "$(realpath "$0")")/cloud-init.yaml")
[ -n "$want_csp" ] || fail "cloud-init.yaml: no Content-Security-Policy line"
for path in "" "no-such-page-$$"; do
  curl -sS $resolve --max-time 30 -D "$tmp/headers" -o /dev/null "$origin/$path" ||
    fail "$origin/$path: no response"
  got_csp=$(tr -d '\r' < "$tmp/headers" | sed -n 's/^[Cc]ontent-[Ss]ecurity-[Pp]olicy: //p')
  [ "$got_csp" = "$want_csp" ] ||
    fail "$origin/$path: Content-Security-Policy [$got_csp] does not match cloud-init.yaml [$want_csp]"
  grep -qi '^strict-transport-security: max-age=[1-9]' "$tmp/headers" ||
    fail "$origin/$path: no Strict-Transport-Security header"
  grep -qi '^x-content-type-options: nosniff' "$tmp/headers" ||
    fail "$origin/$path: no X-Content-Type-Options header"
done

curl -sS $resolve --max-time 30 -D "$tmp/headers" -o /dev/null "$origin/pack/manifest.json" ||
  fail "$origin/pack/manifest.json: no response"
got_cc=$(tr -d '\r' < "$tmp/headers" | sed -n 's/^[Cc]ache-[Cc]ontrol: //p')
[ "$got_cc" = "no-cache" ] ||
  fail "$origin/pack/manifest.json: Cache-Control [$got_cc] must be [no-cache]: the host is not serving the headers in cloud-init.yaml"

if [ -n "$sums" ]; then
  mkdir "$tmp/site"
  awk -v skip=" ${SKIP:-} " 'index(skip, " " $2 " ") == 0' "$sums" > "$tmp/sums"
  sums=$tmp/sums
  awk -v o="$origin" '{print "url = \"" o "/" $2 "\"\noutput = \"" $2 "\""}' "$sums" > "$tmp/curl.conf"
  (cd "$tmp/site" && curl -sSL $resolve --parallel --parallel-max 8 --create-dirs --max-time 120 -K "$tmp/curl.conf") || true
  if ! (cd "$tmp/site" && sha256sum --check --quiet "$sums" 2>&1) > "$tmp/diff"; then
    sed 's/^/::error::/' "$tmp/diff"
    fail "$origin: $(grep -c FAILED "$tmp/diff") file(s) differ from SHA256SUMS"
  fi
  summary="$(wc -l < "$sums") files match SHA256SUMS"
else
  get shell-manifest.json shell-manifest.json
  get pack/manifest.json pack-manifest.json
  missing=0
  for path in $(jq -r '.files[]' "$tmp/shell-manifest.json") \
              $(jq -r '.files[] | "pack/\(.path).gz"' "$tmp/pack-manifest.json"); do
    if ! curl -fsSI $resolve --max-time 30 -o /dev/null "$origin/$path"; then
      echo "::error::$origin/$path: not found"
      missing=$((missing + 1))
    fi
  done
  [ "$missing" = 0 ] || fail "$missing manifest file(s) not found"
  summary="all manifest files present (no SHA256SUMS: contents not checked)"
fi

for name in $names; do
  curl -fsS $resolve --max-time 30 -o /dev/null "https://$name/" ||
    fail "https://$name/: no response"
  echo | openssl s_client -connect "${backend:-$name}:443" -servername "$name" 2>/dev/null |
    openssl x509 -noout -checkend $((min_days * 86400)) >/dev/null ||
    fail "$name: certificate expires within $min_days days; renewal may be failing"
done

echo "OK $origin${backend:+ via $backend}: DNS, headers, $summary, certificates valid $min_days+ days"
