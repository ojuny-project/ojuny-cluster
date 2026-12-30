# Generated hardware for @HOSTNAME@. Put disko.devices here too when disko is imported.
{ self, ... }:
{
  flake.modules.nixos.@HOSTNAME@-hardware =
    { ... }:
    {
      fileSystems."/" = {
        device = "/dev/sda1";
        fsType = "ext4";
      };
      boot.loader.grub.enable = true;
      boot.loader.grub.devices = [ "/dev/sda" ];
    };
}
