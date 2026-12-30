#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 4 ]; then
  echo "usage: ojuny-cluster-scaffold-node <hostname> <overlay-address> <master|node> <system>" >&2
  exit 2
fi

hostname=$1
address=$2
role=$3
system=$4
root=${OJUNY_CLUSTER_ROOT:-$PWD}
template="$root/templates/node"
target="$root/nodes/$hostname"

if [ "$role" != "master" ] && [ "$role" != "node" ]; then
  echo "role must be master or node" >&2
  exit 2
fi
if [ ! -f "$template/host.nix" ]; then
  echo "missing node template at $template" >&2
  exit 1
fi
if [ -e "$target" ]; then
  echo "node directory already exists: $target" >&2
  exit 1
fi

role_module="cluster-node"
if [ "$role" = master ]; then
  role_module="cluster-master"
fi

mkdir -p "$target"
for file in host.nix hardware.nix base-imports.nix imports.nix; do
  sed \
    -e "s|@HOSTNAME@|$hostname|g" \
    -e "s|@ADDRESS@|$address|g" \
    -e "s|@ROLE@|$role|g" \
    -e "s|@ROLE_MODULE@|$role_module|g" \
    -e "s|@SYSTEM@|$system|g" \
    "$template/$file" > "$target/$file"
done

echo "created $target"
