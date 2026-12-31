#!/usr/bin/env bash
set -euo pipefail

normalize_hardware() {
  local target_root="$1"
  local hardware="$2"
  python3 - "$target_root" "$hardware" <<'PY'
import os
import re
import subprocess
import sys

target_root = sys.argv[1] or "/"
hardware = sys.argv[2]


def command_output(command):
    result = subprocess.run(
        command,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
    )
    if result.returncode != 0:
        return ""
    return result.stdout.strip()


def device_uuid(device):
    if not device or device.startswith("none"):
        return ""
    source = device.split("[", 1)[0]
    return command_output(["blkid", "-c", "/dev/null", "-s", "UUID", "-o", "value", source])


for mount in re.findall(r'fileSystems\."([^"]+)"\s*=\s*\{', hardware):
    mount_path = target_root if mount == "/" else os.path.join(target_root, mount.lstrip("/"))
    source = command_output(["findmnt", "-n", "-o", "SOURCE", "--target", mount_path])
    uuid = device_uuid(source)
    if not uuid:
        continue
    pattern = r'(fileSystems\."' + re.escape(mount) + r'"\s*=\s*\{[^}]*?device\s*=\s*")[^"]+(")'
    hardware = re.sub(
        pattern,
        lambda match: match.group(1) + "/dev/disk/by-uuid/" + uuid + match.group(2),
        hardware,
        count=1,
        flags=re.DOTALL,
    )

swaps = []
try:
    with open("/proc/swaps", encoding="utf-8") as handle:
        next(handle, None)
        for line in handle:
            device = line.split()[0]
            if not device.startswith("/dev/") or device.startswith("/dev/zram"):
                continue
            uuid = device_uuid(device)
            if uuid and uuid not in swaps:
                swaps.append(uuid)
except OSError:
    pass
if swaps:
    swap_block = "  swapDevices = [\n" + "\n".join(
        '    {{ device = "/dev/disk/by-uuid/{}"; }}'.format(uuid) for uuid in swaps
    ) + "\n  ];"
    hardware = re.sub(
        r"  swapDevices\s*=\s*\[.*?\];",
        swap_block,
        hardware,
        count=1,
        flags=re.DOTALL,
    )
sys.stdout.write(hardware)
PY
}

master=$(cat /etc/ojuny-cluster/master-url)
raw=$(nixos-generate-config --show-hardware-config 2>/dev/null || true)
raw="$(normalize_hardware "/" "$raw")"
hardware=$(printf '%s' "$raw" | base64 -w0)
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
