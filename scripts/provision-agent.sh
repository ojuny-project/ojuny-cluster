#!/usr/bin/env bash
set -euo pipefail

master=$(cat /etc/ojuny-cluster/master-url)
hardware=$(nixos-generate-config --show-hardware-config 2>/dev/null | base64 -w0 || true)
payload=$(printf '{"hardwareBase64":"%s"}' "$hardware")
args=(-fsS -H 'Content-Type: application/json')
if [ -n "${OJUNY_CLUSTER_PROVISION_TOKEN:-}" ]; then
  args+=(-H "X-Provision-Token: ${OJUNY_CLUSTER_PROVISION_TOKEN}")
fi
response=$(curl "${args[@]}" -d "$payload" "$master/api/provision/register")
printf '%s\n' "$response" > /run/ojuny-cluster-provision.json
node=$(printf '%s' "$response" | sed -n 's/.*"node":"\([^"]*\)".*/\1/p')
id=$(printf '%s' "$response" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
if [ -z "$node" ] || [ -z "$id" ]; then
  echo "provision-agent: registration failed: $response" >&2
  exit 1
fi

# The master has linked this target as $node and saved the flake node files.
# A mounted target root is installed from that flake; without one the target
# remains linked and reports ready for the cluster UI to drive installation.
if [ -d /mnt/etc ] && [ -n "${OJUNY_INSTALL_DISK:-}" ]; then
  flake_dir=/tmp/ojuny-cluster-flake
  rm -rf "$flake_dir"
  if [ -d /var/lib/ojuny-cluster/flake/.git ]; then
    cp -a /var/lib/ojuny-cluster/flake "$flake_dir"
    nixos-install --flake "$flake_dir#$node" --root /mnt --no-root-password
    curl -fsS -X POST "$master/api/provision/$id/installed" >/dev/null
    echo "provision-agent: installed $node"
  fi
fi
echo "provision-agent: linked $node ($id)"
