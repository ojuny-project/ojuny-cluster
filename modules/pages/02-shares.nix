/*
  @menu
  displayname = "Cluster Storage";
  icon = "folder-remote-symbolic";
  order = 10;
  description = "Cluster flake storage and state paths";
  category = "09-Cluster";
*/

{ self, ... }:
{
  flake.modules.nixos.cluster-page-storage =
    { ... }:
    {
      config = {
        /* @option widget = "text"; label = "Cluster flake path"; group = "Storage"; */
        ojuny.cluster.flakePath = "/var/lib/ojuny-cluster/flake";
        /* @option widget = "text"; label = "Cluster state directory"; group = "Storage"; */
        ojuny.cluster.stateDir = "/var/lib/ojuny-cluster";
      };
    };
}
