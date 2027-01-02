# 00 - Flake contract

This document is the governing design for the ojuny-cluster flake. The webUI
application is described separately; the flake owns the configuration model,
the NixOS modules, the node directories, the library and the template apps.

## 1. Entrypoint and outputs

`flake.nix` uses `flake-parts` and `import-tree` over `modules/`, `nodes/`,
`users/`, `services/` and `shares/`. Every file in those directories is a
flake-parts module. Inputs are `nixpkgs`, `flake-parts`, `import-tree`,
`sops-nix`, `deploy-rs` and the `gerbil` source. The flake does not take
`nix-web-gui` as an input and does not wire its service; the bespoke webUI may
reuse nix-web-gui as a reference and library.

Outputs are `nixosConfigurations.<node>`, `nixosModules`, `deploy.nodes`,
`apps` and `checks`. The repository also satisfies the Ojuny template module
contract: `host-imports`, `system-configuration`, `system-hardware`,
`system-bootloader`, `users`, and the template apps `prepare-repo`,
`regenerate-hardware`, `seed-home`, `setup` and `check`.

## 2. Repository layout

```text
flake.nix
modules/
  09-server/               canonical system-hardware, system-bootloader, host-imports
  cluster/                 options, roles, topology, Docker auto-clustering, overlay, secrets, replication, UI
  pages/                   @menu/@option pages and canonical shared modules
  flake/                   outputs, apps, deploy, checks
  lib/                     cluster library
nodes/<hostname>/
  host.nix                 host details and flake.nixosConfigurations.<hostname>
  hardware.nix             this device's hardware, and disko when used
  base-imports.nix         required/shared modules and the role
  imports.nix              component modules for services, users, shares, etc.
users/<name>.nix           flake-parts module declaring a user component
services/<name>.nix        flake-parts module declaring a service component
shares/<name>.nix          flake-parts module declaring a share component
secrets/                   sops yaml files
templates/                 node and component scaffolds
scripts/                   template and cluster helpers
tests/                     checks and gates
docs/                      this contract
```

## 3. Nodes

A node is a directory under `nodes/`. Its four files are flake-parts modules:

- `host.nix`: host details (`hostname`, `role`, `system`, `address`) in
  `flake.cluster.nodes.<host>` and the NixOS `<host>-host` module, plus
  `flake.nixosConfigurations.<host>` importing the four node modules.
- `hardware.nix`: the `<host>-hardware` NixOS module with filesystems, boot
  and optional disko settings.
- `base-imports.nix`: the `<host>-base-imports` NixOS module importing
  `host-imports`, `cluster-base` and the master or node role module.
- `imports.nix`: the list of component module names for this node in
  `flake.cluster.nodeComponents.<host>`, and the `<host>-imports` NixOS module
  importing them through `self.lib.cluster.componentModules`.

Host details in `host.nix` are the source for `flake.deploy.nodes.<host>`:
the deploy target hostname is the node overlay address, SSH user and port,
magic rollback and confirm timeout come from `ojuny.cluster.deploy`, and the
system profile is generated from the node configuration.

## 4. Components

Any component is a flake-parts module. A component can be a plain NixOS module
or a Docker service; Docker is optional.

A service module declares metadata and a NixOS module:

```nix
{ self, ... }:
{
  flake.cluster.services.example = {
    kind = "nixos"; # or "docker", with image, ports, environment, volumes
    ports = [ { name = "http"; port = 8080; protocol = "tcp"; } ];
  };
  flake.modules.nixos.service-example = { config, lib, pkgs, ... }: {
    # normal NixOS configuration
  };
}
```

A user module declares `flake.modules.nixos.user-<name>`. A share module
declares `flake.cluster.shares.<name>` and `flake.modules.nixos.share-<name>`.
A node lists component module names in `imports.nix`; the library turns them
into NixOS imports.

## 5. Auto-clustering library

`modules/lib/cluster.nix` exposes `flake.lib.cluster`:

- `nodes`: host details from `flake.cluster.nodes`.
- `serviceNodes.<service>`: nodes whose component list includes
  `service-<service>`.
- `componentModules.<node>`: component NixOS modules for a node.
- `peersFor node service`: other nodes sharing the service.
- `topology.services.<service>`: `kind`, `ports` and `nodes`, exposed to
  NixOS config as `ojuny.cluster.topology.services.<service>`.

Native services read `config.ojuny.cluster.topology` or call `peersFor` in
their module and configure their own coordination. Docker services are
auto-clustered by `modules/cluster/05-links.nix`: a Docker service assigned to
one node runs as an `oci-containers` container; a Docker service assigned to
multiple nodes becomes one Docker Swarm service deployed from the leader master
with placement labels and replicas equal to the node count.

## 6. Roles and options

`ojuny.cluster.*` is declared in `modules/cluster/00-options.nix`: role,
hostname, domain, flake path, state directory, masters, node addresses,
topology, Swarm, webUI, replication, secrets, overlay and deploy settings.
Annotated page assignments stay in plain attribute sets; the gate in
`tests/check-module-shape.sh` rejects `lib.mkMerge` and pages without `@menu`.

- Master: Docker Swarm manager, replicated flake repository, webUI unit,
  overlay entry/exit, reverse proxy and DNS.
- Node: Docker Swarm worker, overlay client and configured services.

The webUI service contract is systemd unit `ojuny-cluster-ui` running
`bin/ojuny-cluster-ui` from `ojuny.cluster.ui.package` with `PORT`,
`BIND_ADDRESS`, `PAM_SERVICE`, `CLUSTER_FLAKE_PATH` and `CLUSTER_STATE_DIR`.

## 7. Secrets and overlay

`sops-nix` parses `secrets/*.yaml` into `sops.secrets.<name>`. `.sops.yaml`
holds creation rules; no secret material is tracked.

`modules/cluster/07-overlay.nix` creates WireGuard interface
`ojuny-cluster`, trusts it in the firewall and opens the overlay port. Masters
set entry and run DNS and proxy by default. Gerbil relay/client package is a
reserved option for tunnel implementation.

## 8. Template contract and apps

`scripts/check-template.py` validates the required files, required modules,
host and Nix evaluation. `prepare-repo`, `regenerate-hardware`, `seed-home`,
`setup`, `generate-hw`, `generate-user`, `create-new-system` and `check` are
exposed as apps. `cluster-deploy` and `scaffold-node` are cluster additions.
`ojuny.repoPath` remains the installed flake path convention.

Every template declares its own upstream URL through `ojuny.flakeUpstream` in
its generated configuration module. Maintainers set that value to their own
mainline repository; forks inherit it unchanged. When non-empty, the system
projects it to `/etc/ojuny/flake-upstream` as one URL followed by a newline,
mode `0644`; empty omits the file. Tools resolve upstream as: explicit
`upstream` git remote, host direct fork parent metadata,
`/etc/ojuny/flake-upstream` for the installed flake, saved selection, then
manual entry. No repository organization or template URL is hardcoded.
`prepare-repo --upstream-url <url>` writes the value when creating a new
configuration module and preserves an existing assignment when omitted.

## 9. Checks and gates

- `checks.cluster-eval`: evaluates host role, Swarm, overlay, topology,
  deploy-rs host data and the webUI unit contract.
- `checks.template`: static validation of the Ojuny template contract.
- `checks.module-shape`: rejects `lib.mkMerge` and pages without `@menu`.
- `checks.no-secrets`: rejects tracked secret material.
- `checks.cluster-vm`: boots a master and a node, joins Swarm and checks the
  overlay interface and generated files.
