{ self, ... }:
{
  flake.modules.nixos.user-example =
    { pkgs, ... }:
    {
      users.users.example = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
        shell = pkgs.bash;
      };
    };
}
