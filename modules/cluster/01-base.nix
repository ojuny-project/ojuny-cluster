{ self, ... }:
{
  flake.modules.nixos.cluster-base =
    { config, lib, ... }:
    {
      imports = [
        self.modules.nixos.cluster-options
        self.modules.nixos.cluster-topology
        self.modules.nixos.cluster-docker
        self.modules.nixos.cluster-overlay
        self.modules.nixos.cluster-secrets
        self.modules.nixos.cluster-page-storage
        self.modules.nixos.cluster-page-deploy
        self.modules.nixos.cluster-page-secrets
      ];

      config = lib.mkIf config.ojuny.cluster.enable {
        nix.settings.experimental-features = [
          "nix-command"
          "flakes"
        ];
        networking.hostName = lib.mkDefault config.ojuny.cluster.hostname;
        system.stateVersion = lib.mkDefault "26.11";
        networking.firewall.enable = lib.mkDefault true;
      };
    };
}
