/*
  @menu
  displayname = "Cluster Networking";
  icon = "network-workgroup-symbolic";
  order = 20;
  description = "Overlay networking and VPN tunnels";
  category = "02-Core";
*/

{ self, ... }:
{
  flake.modules.nixos.system-networking =
    { ... }:
    {
      config = {
        /* @option widget = "switch"; label = "Enable overlay networking"; group = "Overlay"; */
        ojuny.cluster.overlay.enable = true;
        /* @option widget = "text"; label = "Cluster domain"; group = "Overlay"; */
        ojuny.cluster.domain = "cluster.local";
        /* @option widget = "spin"; label = "Overlay listen port"; group = "Overlay"; min = 1; max = 65535; unit = "port"; */
        ojuny.cluster.overlay.port = 51820;
      };
    };
}
