#!/usr/bin/env bash
set -euo pipefail

root="${OJUNY_ROOT:-$PWD}"
hostname=""
role="node"
address="10.44.0.2"
state_version="26.11"

while [ "$#" -gt 0 ]; do
  case "$1" in
  --force) shift ;;
  --hostname=*) hostname="${1#*=}"; shift ;;
  --hostname) hostname=$2; shift 2 ;;
  --role) role=$2; shift 2 ;;
  --address) address=$2; shift 2 ;;
  --state-version=*) state_version="${1#*=}"; shift ;;
  --state-version) state_version=$2; shift 2 ;;
  *)
    echo "create-new-system: unknown argument: $1" >&2
    exit 2
    ;;
  esac
done

if [ -z "$hostname" ]; then
  read -rp "Hostname [ojuny]: " hostname
  hostname=${hostname:-ojuny}
fi

target="$root/nodes/$hostname"
if [ -e "$target" ]; then
  echo "create-new-system: $target already exists" >&2
  exit 1
fi

template="$root/templates/node"
role_module="cluster-node"
if [ "$role" = master ]; then
  role_module="cluster-master"
fi
arch=$(uname -m)
system="x86_64-linux"
if [ "$arch" = aarch64 ] || [ "$arch" = arm64 ]; then
  system="aarch64-linux"
fi

mkdir -p "$target"
for file in host.nix hardware.nix base-imports.nix imports.nix; do
  sed \
    -e "s|@HOSTNAME@|$hostname|g" \
    -e "s|@ROLE@|$role|g" \
    -e "s|@ROLE_MODULE@|$role_module|g" \
    -e "s|@ADDRESS@|$address|g" \
    -e "s|@SYSTEM@|$system|g" \
    "$template/$file" > "$target/$file"
done

echo "create-new-system: created nodes/$hostname"
