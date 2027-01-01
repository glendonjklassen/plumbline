#!/bin/sh
set -eu
dir=$(dirname "$(realpath "$0")")
awk '
  function unquote(s) { sub(/^"/, "", s); sub(/"$/, "", s); return s }
  function rest(from,   s, i) { s = $from; for (i = from + 1; i <= NF; i++) s = s " " $i; return unquote(s) }
  /^      \(security\) \{$/ { in_security = 1; next }
  in_security && /^          header \{$/ { in_header = 1; print "/*"; next }
  in_header && /^          \}$/ { in_header = 0; in_security = 0; next }
  in_header && $1 !~ /^-/ { print "  " $1 ": " rest(2) }
  $1 == "@shell" && $2 == "path" { for (i = 3; i <= NF; i++) shell[++shells] = $i }
  $1 == "header" && $2 == "@pack" { pack = "  " $3 ": " rest(4) }
  $1 == "header" && $2 == "@shell" { name = $3; value = rest(4) }
  END {
    if (!pack || !shells || !name) exit 1
    print "/pack/*"
    print pack
    for (i = 1; i <= shells; i++) {
      print shell[i]
      print "  ! " name
      print "  " name ": " value
    }
  }
' "$dir/../hetzner/cloud-init.yaml"
