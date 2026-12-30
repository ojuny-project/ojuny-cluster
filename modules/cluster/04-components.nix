{ self, ... }:
{
  flake.modules.nixos.cluster-topology =
    { config, lib, ... }:
    {
      config = lib.mkIf config.ojuny.cluster.enable {
        ojuny.cluster.topology = self.lib.cluster.topology;
      };
    };
}
