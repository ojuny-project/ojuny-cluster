/*
  @menu
  displayname = "Users";
  icon = "avatar-default-symbolic";
  order = 10;
  description = "User Accounts";
  category = "01-Users";
*/

{ self, ... }:
{
  flake.modules.nixos.users =
    { pkgs, ... }:
    {
      config = {
        /* @option widget = "users"; label = "Accounts"; */
        users.users = {
          user = {
            isNormalUser = true;
            uid = 1000;
            description = "Primary account";
            extraGroups = [
              "networkmanager"
              "wheel"
            ];
            hashedPassword = "!";
            openssh.authorizedKeys.keys = [ ];
            shell = pkgs.bash;
          };
        };
        ojuny.primaryUser = "user";
      };
    };
}
