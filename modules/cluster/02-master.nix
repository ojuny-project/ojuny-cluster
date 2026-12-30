{ self, ... }:
{
  flake.modules.nixos.cluster-master =
    { config, lib, pkgs, ... }:
    let
      cfg = config.ojuny.cluster;
      firstMaster = if cfg.masters != [ ] then lib.head cfg.masters else cfg.hostname;
      firstMasterAddress = cfg.nodeAddresses.${firstMaster} or "127.0.0.1";
      isFirst = cfg.hostname == firstMaster;
      swarmStart = pkgs.writeShellApplication {
        name = "ojuny-cluster-swarm-start";
        runtimeInputs = [
          pkgs.docker
          pkgs.coreutils
        ];
        text = ''
          set -eu
          state='${cfg.stateDir}/swarm'
          mkdir -p "$state"
          current=$(docker info --format '{{.Swarm.LocalNodeState}}' 2>/dev/null || true)
          if [ "$current" = "active" ]; then
            exit 0
          fi
          if [ '${if isFirst then "1" else "0"}' = "1" ]; then
            docker swarm init --advertise-addr '${firstMasterAddress}' --data-path-addr '${firstMasterAddress}'
            docker swarm join-token -q manager > "$state/manager-token"
            docker swarm join-token -q worker > "$state/worker-token"
            chmod 600 "$state/manager-token" "$state/worker-token"
          else
            token_file='${cfg.swarm.managerTokenFile}'
            if [ ! -s "$token_file" ]; then
              echo "missing Swarm manager token at $token_file" >&2
              exit 1
            fi
            token=$(cat "$token_file")
            docker swarm join --token "$token" '${firstMasterAddress}:2377'
          fi
        '';
      };
    in
    {
      imports = [
        self.modules.nixos.cluster-base
        self.modules.nixos.cluster-replication
        self.modules.nixos.cluster-ui
      ];

      config = lib.mkIf (cfg.enable && cfg.role == "master") {
        virtualisation.docker.enable = cfg.swarm.enable;

        systemd.services.ojuny-cluster-swarm = lib.mkIf cfg.swarm.enable {
          description = "Bootstrap or join Docker Swarm as a manager";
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
            ExecStart = "${swarmStart}/bin/ojuny-cluster-swarm-start";
          };
        };

        services.dnsmasq.enable = cfg.overlay.dnsEnable;
        services.caddy.enable = cfg.overlay.proxyEnable;
      };
    };
}
