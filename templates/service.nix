{ self, ... }:
{
  # kind = "nixos" for a plain NixOS module (shown here) or "docker" with image and ports.
  cluster.services.example = {
    kind = "nixos";
    ports = [
      {
        name = "http";
        port = 8080;
        protocol = "tcp";
      }
    ];
  };

  flake.modules.nixos.service-example =
    { config, lib, pkgs, ... }:
    let
      peers = self.lib.cluster.peersFor config.ojuny.cluster.hostname "example";
    in
    {
      # Native services use normal NixOS options. Auto-clustered peers are in
      # config.ojuny.cluster.topology.services.example.nodes and `peers`.
      systemd.services.example = {
        description = "Example native service";
        wantedBy = [ "multi-user.target" ];
        serviceConfig.ExecStart = "${pkgs.hello}/bin/hello";
      };
      networking.firewall.allowedTCPPorts = [ 8080 ];
    };
}
