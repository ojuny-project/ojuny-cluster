{
  self,
  inputs,
  config,
  lib,
  ...
}:
let
  cluster = config.cluster;
  serviceNodes = lib.mapAttrs (
    name: _:
    lib.filter (node: lib.elem "service-${name}" (cluster.nodeComponents.${node} or [ ])) (lib.attrNames cluster.nodes)
  ) cluster.services;
in
{
  options.cluster = {
    nodes = lib.mkOption {
      type = lib.types.attrsOf (lib.types.attrsOf lib.types.anything);
      default = { };
      description = "Node host details declared by nodes/<hostname>/host.nix.";
    };
    nodeComponents = lib.mkOption {
      type = lib.types.attrsOf (lib.types.listOf lib.types.str);
      default = { };
      description = "Component module names assigned to each node.";
    };
    services = lib.mkOption {
      type = lib.types.attrsOf lib.types.anything;
      default = { };
      description = "Service component metadata.";
    };
    shares = lib.mkOption {
      type = lib.types.attrsOf lib.types.anything;
      default = { };
      description = "Share component metadata.";
    };
    users = lib.mkOption {
      type = lib.types.attrsOf lib.types.anything;
      default = { };
      description = "User component metadata.";
    };
  };

  config.flake.cluster = cluster;

  config.flake.lib.cluster = {
    inherit (cluster) nodes services shares;
    inherit serviceNodes;

    componentModules = node: map (component: self.modules.nixos.${component}) (cluster.nodeComponents.${node} or [ ]);

    peersFor = node: service: lib.filter (peer: peer != node) (serviceNodes.${service} or [ ]);

    topology = {
      services = lib.mapAttrs (
        name: meta:
        {
          kind = meta.kind or "nixos";
          ports = meta.ports or [ ];
          nodes = serviceNodes.${name} or [ ];
        }
      ) cluster.services;
      shares = cluster.shares;
    };
  };
}
