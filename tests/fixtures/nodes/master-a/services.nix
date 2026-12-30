{ ... }:
{
  ojuny.cluster.masters = [ "master-a" ];
  ojuny.cluster.components.directories = {
    services = ../../services;
    users = ../../users;
    shares = ../../shares;
  };
  ojuny.cluster.linksFile = ../../links.nix;
  ojuny.cluster.node.services = [ "web" ];
  ojuny.cluster.node.users = [ "alice" ];
}
