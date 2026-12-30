{ self, ... }:
{
  flake.nixosModules = {
    default = self.modules.nixos.cluster-base;
    master = self.modules.nixos.cluster-master;
    node = self.modules.nixos.cluster-node;
  };
}
