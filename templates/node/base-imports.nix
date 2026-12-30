{ self, ... }:
{
  flake.modules.nixos.@HOSTNAME@-base-imports =
    { ... }:
    {
      imports = [
        self.modules.nixos.host-imports
        self.modules.nixos.@ROLE_MODULE@
      ];
    };
}
