{
  inputs,
  self,
  lib,
  ...
}:
{
  flake.deploy.nodes = lib.mapAttrs (
    name: node:
    let
      configuration = self.nixosConfigurations.${name};
      cluster = configuration.config.ojuny.cluster;
    in
    {
      hostname = if (node.address or "") != "" then node.address else name;
      sshUser = cluster.deploy.sshUser;
      sshOpts = [ "-p" (toString cluster.deploy.sshPort) ];
      magicRollback = cluster.deploy.magicRollback;
      autoRollback = cluster.deploy.autoRollback;
      confirmTimeout = cluster.deploy.confirmTimeout;
      profiles.system = {
        user = "root";
        path = inputs.deploy-rs.lib.${node.system or "x86_64-linux"}.activate.nixos configuration;
      };
    }
  ) (self.cluster.nodes or { });
}
