{ self, inputs, ... }:
{
  flake.modules.nixos.host-imports = {
    imports = [
      self.modules.nixos.system-configuration
      self.modules.nixos.system-networking
      self.modules.nixos.system-hardware
      self.modules.nixos.system-bootloader
      self.modules.nixos.users
      inputs.vgit.nixosModules.default
    ];

    config.services.vgit.enable = true;
  };
}
