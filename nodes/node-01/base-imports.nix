{ self, ... }:
{
  flake.modules.nixos.node-01-base-imports =
    { ... }:
    {
      imports = [
        self.modules.nixos.host-imports
        self.modules.nixos.cluster-master
      ];
    };
}
