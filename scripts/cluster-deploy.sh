#!/usr/bin/env bash
set -euo pipefail

action=${1:-}
host=${2:-}
state_dir=${OJUNY_CLUSTER_STATE_DIR:-/var/lib/ojuny-cluster}
history="$state_dir/deploy-history.jsonl"
flake=${OJUNY_CLUSTER_FLAKE_PATH:-$PWD}

usage() {
  echo "usage: ojuny-cluster-deploy build|push|confirm <host>" >&2
  exit 2
}

record() {
  local status=$1
  local detail=$2
  mkdir -p "$state_dir"
  printf '{"time":"%s","host":"%s","action":"%s","status":"%s","detail":"%s"}\n' \
    "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$host" "$action" "$status" "$detail" >> "$history"
}

if [ -z "$action" ] || [ -z "$host" ]; then
  usage
fi

case "$action" in
  build)
    if nix build "$flake#nixosConfigurations.$host.config.system.build.toplevel" --no-link; then
      record ok "build"
    else
      record failed "build"
      exit 1
    fi
    ;;
  push)
    if [ -z "${OJUNY_CLUSTER_DEPLOY_BIN:-}" ]; then
      echo "OJUNY_CLUSTER_DEPLOY_BIN is not set" >&2
      exit 1
    fi
    if "$OJUNY_CLUSTER_DEPLOY_BIN" "$flake#deploy.nodes.$host"; then
      record ok "push"
    else
      record failed "push"
      exit 1
    fi
    ;;
  confirm)
    address=$(nix eval --raw "$flake#nixosConfigurations.$host.config.ojuny.cluster.overlay.address" 2>/dev/null || true)
    if [ -z "$address" ]; then
      record failed "confirm: no overlay address"
      exit 1
    fi
    if ssh -o BatchMode=yes -o ConnectTimeout=10 "root@$address" true; then
      record ok "confirm"
    else
      record failed "confirm"
      exit 1
    fi
    ;;
  *)
    usage
    ;;
esac
