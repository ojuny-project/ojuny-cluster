#!/usr/bin/env bash
set -euo pipefail

gui=${1:?usage: gui-smoke.sh <gui-binary> <flake-root>}
source_root=${2:?usage: gui-smoke.sh <gui-binary> <flake-root>}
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

port=${GUI_TEST_PORT:-18991}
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
  echo "gui-smoke: server did not print token" >&2
  exit 1
fi

base="http://127.0.0.1:$port"
cookie="$tmp/cookie"
unauth_status=$(curl -sS -o /dev/null -w '%{http_code}' "$base/api/cluster")
if [ "$unauth_status" != "401" ]; then
  echo "gui-smoke: unauthenticated cluster request returned $unauth_status" >&2
  exit 1
fi
bad_token_status=$(curl -sS -o /dev/null -w '%{http_code}' -H 'Content-Type: application/json' \
  -d '{"token":"wrong"}' "$base/api/session")
if [ "$bad_token_status" != "401" ]; then
  echo "gui-smoke: invalid token returned $bad_token_status" >&2
  exit 1
fi
session=$(curl -sS -c "$cookie" -H 'Content-Type: application/json' \
  -d "{\"token\":\"$token\"}" "$base/api/session") || {
  echo "gui-smoke: login request failed" >&2
  cat "$log" >&2
  exit 1
}
csrf=$(printf '%s' "$session" | sed -n 's/.*"csrf":"\([^"]*\)".*/\1/p')
if [ -z "$csrf" ]; then
  echo "gui-smoke: login failed: $session" >&2
  cat "$log" >&2
  exit 1
fi

cluster=$(curl -sS -b "$cookie" "$base/api/cluster") || {
  echo "gui-smoke: cluster request failed" >&2
  cat "$log" >&2
  exit 1
}
if ! printf '%s' "$cluster" | grep -q '"node-01"'; then
  echo "gui-smoke: cluster missing node: $cluster" >&2
  cat "$log" >&2
  exit 1
fi
if ! printf '%s' "$cluster" | grep -q '"flakePath"'; then
  echo "gui-smoke: cluster missing flakePath: $cluster" >&2
  exit 1
fi

csrf_status=$(curl -sS -o /dev/null -w '%{http_code}' -b "$cookie" -H 'Content-Type: application/json' \
  -d '{"name":"nocsrf"}' "$base/api/users")
if [ "$csrf_status" != "403" ]; then
  echo "gui-smoke: missing CSRF token returned $csrf_status" >&2
  exit 1
fi

terminal=$(curl -sS -b "$cookie" "$base/api/terminal")
if ! printf '%s' "$terminal" | grep -q '"node-01"'; then
  echo "gui-smoke: terminal route missing nodes: $terminal" >&2
  exit 1
fi

curl -sS -b "$cookie" -H "X-CSRF-Token: $csrf" -H 'Content-Type: application/json' \
  -d '{"name":"bob","description":"Bob","groups":["wheel"],"keys":[],"shell":"bash","ageRecipient":"age1testrecipient"}' \
  "$base/api/users" >/dev/null
diff=$(curl -sS -b "$cookie" "$base/api/diff")
if ! printf '%s' "$diff" | grep -q 'users/bob.nix'; then
  echo "gui-smoke: staged user missing from diff: $diff" >&2
  exit 1
fi

save_status=$(curl -sS -o "$tmp/save.json" -w '%{http_code}' -b "$cookie" \
  -H "X-CSRF-Token: $csrf" -H 'Content-Type: application/json' \
  -d '{}' "$base/api/save")
if [ "$save_status" != "200" ]; then
  echo "gui-smoke: valid save failed ($save_status): $(cat "$tmp/save.json")" >&2
  cat "$log" >&2
  exit 1
fi
if [ ! -f "$tmp/flake/users/bob.nix" ]; then
  echo "gui-smoke: saved user file missing" >&2
  exit 1
fi
grep -q 'users.users.bob' "$tmp/flake/users/bob.nix"

status=$(curl -sS -o "$tmp/recipients.json" -w '%{http_code}' -b "$cookie" \
  -H "X-CSRF-Token: $csrf" -H 'Content-Type: application/json' \
  -d '{}' "$base/api/secrets/recipients")
if [ "$status" != "200" ] || ! grep -q 'age1testrecipient' "$tmp/recipients.json"; then
  echo "gui-smoke: recipient derivation failed ($status): $(cat "$tmp/recipients.json")" >&2
  exit 1
fi
diff=$(curl -sS -b "$cookie" "$base/api/diff")
if ! printf '%s' "$diff" | grep -q '.sops.yaml'; then
  echo "gui-smoke: staged .sops.yaml missing from diff" >&2
  exit 1
fi

curl -sS -b "$cookie" -H "X-CSRF-Token: $csrf" -H 'Content-Type: application/json' \
  -d '{"path":"users/bad.nix","content":"{ self, ... }: { users"}' \
  "$base/api/stage" >/dev/null
status=$(curl -sS -o "$tmp/save-fail.json" -w '%{http_code}' -b "$cookie" \
  -H "X-CSRF-Token: $csrf" -H 'Content-Type: application/json' \
  -d '{}' "$base/api/save")
if [ "$status" = "200" ]; then
  echo "gui-smoke: invalid save was accepted" >&2
  cat "$tmp/save-fail.json" >&2
  exit 1
fi
test ! -e "$tmp/flake/users/bad.nix"

curl -sS -b "$cookie" -H "X-CSRF-Token: $csrf" -H 'Content-Type: application/json' \
  -d '{"node":"node-01","command":"true"}' "$base/api/terminal" >/dev/null
for _ in $(seq 1 50); do
  jobs=$(curl -sS -b "$cookie" "$base/api/jobs")
  if printf '%s' "$jobs" | grep -q '"kind":"terminal"'; then
    break
  fi
  sleep 0.1
done
if ! printf '%s' "$jobs" | grep -q '"kind":"terminal"'; then
  echo "gui-smoke: terminal job was not recorded: $jobs" >&2
  exit 1
fi
test -f "$tmp/state/jobs.json"
grep -q 'terminal' "$tmp/state/jobs.json"

echo "gui-smoke: ok"
