#!/usr/bin/env bash
set -euo pipefail

gui=${1:?usage: gui-browser.sh <gui-binary> <flake-root> <chromium> <font-dir>}
source_root=${2:?usage: gui-browser.sh <gui-binary> <flake-root> <chromium> <font-dir>}
chromium=${3:?usage: gui-browser.sh <gui-binary> <flake-root> <chromium> <font-dir>}
font_dir=${4:?usage: gui-browser.sh <gui-binary> <flake-root> <chromium> <font-dir>}
tmp=$(mktemp -d)
pid=""
cleanup() {
  if [ -n "$pid" ]; then
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT

mkdir -p "$tmp/flake"
for item in flake.nix flake.lock modules nodes users services shares cluster secrets templates scripts docs tests; do
  if [ -e "$source_root/$item" ]; then
    cp -a "$source_root/$item" "$tmp/flake/"
  fi
done
chmod -R u+w "$tmp/flake"

port=${GUI_BROWSER_PORT:-18993}
log="$tmp/server.log"
"$gui" run --flake "$tmp/flake" --port "$port" --bind 127.0.0.1 --state-dir "$tmp/state" --no-open >"$log" 2>&1 &
pid=$!

token=""
for _ in $(seq 1 100); do
  token=$(sed -n 's/.*token=//p' "$log" | head -n1 || true)
  [ -n "$token" ] && break
  if ! kill -0 "$pid" 2>/dev/null; then
    cat "$log" >&2
    exit 1
  fi
  sleep 0.1
done
if [ -z "$token" ]; then
  cat "$log" >&2
  echo "gui-browser: server did not print token" >&2
  exit 1
fi

export HOME="$tmp/home"
export XDG_CONFIG_HOME="$tmp/config"
export XDG_CACHE_HOME="$tmp/cache"
mkdir -p "$HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$tmp/fontcache"
cat >"$tmp/fonts.conf" <<EOF
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <dir>$font_dir</dir>
  <cachedir>$tmp/fontcache</cachedir>
</fontconfig>
EOF
export FONTCONFIG_FILE="$tmp/fonts.conf"

check_view() {
  local view=$1 marker=$2
  local profile="$tmp/chrome-$view"
  timeout 20 "$chromium" \
    --headless=new \
    --no-sandbox \
    --disable-gpu \
    --disable-dev-shm-usage \
    --disable-crash-reporter \
    --disable-breakpad \
    --disable-extensions \
    --disable-sync \
    --disable-background-networking \
    --disable-component-update \
    --no-first-run \
    --no-zygote \
    --single-process \
    --user-data-dir="$profile" \
    --virtual-time-budget=5000 \
    --dump-dom "http://127.0.0.1:$port/?token=$token&view=$view&noevents=1" \
    >"$tmp/$view.html" 2>"$tmp/$view.err" || {
      cat "$tmp/$view.err" >&2
      return 1
    }
  if ! grep -q "$marker" "$tmp/$view.html"; then
    echo "gui-browser: view $view missing marker '$marker'" >&2
    cat "$tmp/$view.err" >&2
    return 1
  fi
}

check_view cluster "Connections"
check_view nodes "Nodes"
check_view users "New user component"
check_view shares "New share component"
check_view services "New service component"
check_view secrets "New secret"
check_view networking "Overlay networking"
echo "gui-browser: ok"
