{ self, inputs, ... }:
let
  hostname = "@HOSTNAME@";
  system = "@SYSTEM@";
  address = "@ADDRESS@";
in
{
  cluster.nodes.@HOSTNAME@ = {
    inherit hostname system address;
    role = "@ROLE@";
  };

  flake.modules.nixos.@HOSTNAME@-host =
    { lib, ... }:
    {
      networking.hostName = lib.mkForce hostname;
      system.stateVersion = "26.11";
      ojuny.cluster.hostname = hostname;
      ojuny.cluster.role = "@ROLE@";
      ojuny.cluster.overlay.address = address;
      ojuny.cluster.overlay.entry = "@ROLE@" == "master";
      ojuny.cluster.overlay.dnsEnable = "@ROLE@" == "master";
      ojuny.cluster.overlay.proxyEnable = "@ROLE@" == "master";
      ojuny.cluster.masters = [ ];
      ojuny.cluster.nodeAddresses = {
        ${hostname} = address;
      };
      ojuny.cluster.ui.enable = "@ROLE@" == "master";
      ojuny.cluster.ui.package = lib.mkDefault self.packages.${system}.ojuny-cluster-gui;
      ojuny.cluster.replication.leader = if "@ROLE@" == "master" then hostname else "";
    };

  flake.nixosConfigurations.@HOSTNAME@ = inputs.nixpkgs.lib.nixosSystem {
    inherit system;
    modules = [
      self.modules.nixos.@HOSTNAME@-host
      self.modules.nixos.@HOSTNAME@-hardware
      self.modules.nixos.@HOSTNAME@-base-imports
      self.modules.nixos.@HOSTNAME@-imports
    ];
  };
}
