{ self, inputs, ... }:
let
  hostname = "node-01";
  system = "x86_64-linux";
  address = "10.44.0.1";
in
{
  cluster.nodes.node-01 = {
    inherit hostname system address;
    role = "master";
    ageRecipient = "";
  };

  flake.modules.nixos.node-01-host =
    { lib, ... }:
    {
      networking.hostName = lib.mkForce hostname;
      system.stateVersion = "26.11";
      ojuny.cluster.hostname = hostname;
      ojuny.cluster.role = "master";
      ojuny.cluster.overlay.address = address;
      ojuny.cluster.overlay.entry = true;
      ojuny.cluster.overlay.dnsEnable = true;
      ojuny.cluster.overlay.proxyEnable = true;
      ojuny.cluster.masters = [ hostname ];
      ojuny.cluster.nodeAddresses = {
        ${hostname} = address;
      };
      ojuny.cluster.ui.enable = true;
      ojuny.cluster.ui.package = lib.mkDefault self.packages.${system}.ojuny-cluster-gui;
      ojuny.cluster.replication.leader = hostname;
    };

  flake.nixosConfigurations.node-01 = inputs.nixpkgs.lib.nixosSystem {
    inherit system;
    modules = [
      self.modules.nixos.node-01-host
      self.modules.nixos.node-01-hardware
      self.modules.nixos.node-01-base-imports
      self.modules.nixos.node-01-imports
    ];
  };
}
