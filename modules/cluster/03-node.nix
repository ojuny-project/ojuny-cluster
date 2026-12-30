{ self, ... }:
{
  flake.modules.nixos.cluster-node =
    { config, lib, pkgs, ... }:
    let
      cfg = config.ojuny.cluster;
      firstMaster = if cfg.masters != [ ] then lib.head cfg.masters else cfg.hostname;
      firstMasterAddress = cfg.nodeAddresses.${firstMaster} or "127.0.0.1";
      swarmJoin = pkgs.writeShellApplication {
        name = "ojuny-cluster-swarm-join";
        runtimeInputs = [
          pkgs.docker
          pkgs.coreutils
        ];
        text = ''
          set -eu
          current=$(docker info --format '{{.Swarm.LocalNodeState}}' 2>/dev/null || true)
          if [ "$current" = "active" ]; then
            exit 0
          fi
          token_file='${cfg.swarm.workerTokenFile}'
          if [ ! -s "$token_file" ]; then
            echo "missing Swarm worker token at $token_file" >&2
            exit 1
          fi
          token=$(cat "$token_file")
          docker swarm join --token "$token" '${firstMasterAddress}:2377'
        '';
      };
    in
    {
      imports = [ self.modules.nixos.cluster-base ];

      config = lib.mkIf (cfg.enable && cfg.role == "node") {
        virtualisation.docker.enable = cfg.swarm.enable;

        systemd.services.ojuny-cluster-swarm = lib.mkIf cfg.swarm.enable {
          description = "Join Docker Swarm as a worker";
          wantedBy = [ "multi-user.target" ];
          after = [
            "docker.service"
            "network-online.target"
            "wireguard-ojuny-cluster.service"
          ];
          wants = [ "network-online.target" ];
          requires = [ "docker.service" ];
          serviceConfig = {
            Type = "oneshot";
            RemainAfterExit = true;
            ExecStart = "${swarmJoin}/bin/ojuny-cluster-swarm-join";
          };
        };
      };
    };
}
