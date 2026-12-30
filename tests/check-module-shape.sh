#!/usr/bin/env bash
set -euo pipefail

root=${1:?usage: check-module-shape.sh <root>}
status=0

if grep -R -n --include='*.nix' 'mkMerge' "$root/modules"; then
  echo "module shape gate: lib.mkMerge is not allowed in modules" >&2
  status=1
fi

for file in "$root"/modules/pages/*.nix; do
  if grep -q '@option' "$file" && ! grep -q '@menu' "$file"; then
    echo "module shape gate: $file has @option without @menu" >&2
    status=1
  fi
done

exit "$status"
