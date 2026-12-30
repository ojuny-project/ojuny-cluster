/*
  @menu
  displayname = "Cluster Secrets";
  icon = "dialog-password-symbolic";
  order = 30;
  description = "SOPS-managed cluster secrets";
  category = "09-Cluster";
*/

{ self, ... }:
{
  flake.modules.nixos.cluster-page-secrets =
    { ... }:
    {
      config = {
        /* @option widget = "switch"; label = "Enable cluster secrets"; group = "Secrets"; */
        ojuny.cluster.secrets.enable = true;
        /* @option widget = "text"; label = "Age key file"; group = "Secrets"; */
        ojuny.cluster.secrets.ageKeyFile = "/var/lib/sops-nix/key.txt";
      };
    };
}
