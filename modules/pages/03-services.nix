/*
  @menu
  displayname = "Cluster Deployment";
  icon = "applications-system-symbolic";
  order = 20;
  description = "Deploy rollback and host update settings";
  category = "09-Cluster";
*/

{ self, ... }:
{
  flake.modules.nixos.cluster-page-deploy =
    { ... }:
    {
      config = {
        /* @option widget = "switch"; label = "Magic rollback"; group = "Deploy"; */
        ojuny.cluster.deploy.magicRollback = true;
        /* @option widget = "switch"; label = "Automatic rollback"; group = "Deploy"; */
        ojuny.cluster.deploy.autoRollback = true;
        /* @option widget = "spin"; label = "Confirm timeout"; group = "Deploy"; min = 5; max = 3600; unit = "s"; */
        ojuny.cluster.deploy.confirmTimeout = 60;
      };
    };
}
