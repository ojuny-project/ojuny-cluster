#!/usr/bin/env bash
set -euo pipefail

root=${1:?usage: gui-frontend-check.sh <root>}
js="$root/gui/frontend/app.js"
html="$root/gui/frontend/index.html"

for view in cluster nodes users shares services secrets networking; do
  grep -q "\"$view\"" "$js"
done

for endpoint in /api/session /api/cluster /api/stage /api/diff /api/save /api/discard \
  /api/nodes /api/users /api/shares /api/services /api/links /api/networking \
  /api/secrets /api/jobs /api/terminal /api/events; do
  grep -q "$endpoint" "$js" || grep -q "${endpoint}/" "$js" || grep -q "$endpoint" "$root/gui/server/src/main.rs"
done

grep -q 'raw-content' "$js"
grep -q 'terminal-open' "$js"
grep -q 'terminal-input' "$js"
grep -q 'confirm-save' "$js"
grep -q 'sops-config' "$js"
grep -q 'edit-peers' "$js"
grep -q 'app.js' "$html"
grep -q 'style.css' "$html"
echo "gui-frontend-check: ok"
