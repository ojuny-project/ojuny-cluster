{ self, ... }:
{
  flake.modules.nixos.cluster-replication =
    { config, lib, pkgs, ... }:
    let
      cfg = config.ojuny.cluster;
      leaderAddress = cfg.nodeAddresses.${cfg.replication.leader} or "";
      remoteUrl =
        if cfg.replication.remoteUrl != "" then
          cfg.replication.remoteUrl
        else
          "ssh://root@${if leaderAddress != "" then leaderAddress else cfg.replication.leader}${cfg.flakePath}";
      sync = pkgs.writeShellApplication {
        name = "ojuny-cluster-flake-sync";
        runtimeInputs = [
          pkgs.git
          pkgs.openssh
          pkgs.coreutils
        ];
        text = ''
          set -eu
          if [ '${cfg.hostname}' = '${cfg.replication.leader}' ]; then
            exit 0
          fi
          flake_path='${cfg.flakePath}'
          remote='${remoteUrl}'
          branch='${cfg.replication.branch}'
          if [ ! -d "$flake_path/.git" ]; then
            mkdir -p "$(dirname "$flake_path")"
            git clone --branch "$branch" "$remote" "$flake_path"
          else
            git -C "$flake_path" fetch "$remote" "$branch"
            git -C "$flake_path" merge --ff-only FETCH_HEAD
          fi
        '';
      };
    in
    {
      config = lib.mkIf (cfg.enable && cfg.role == "master" && cfg.replication.enable) {
        systemd.services.ojuny-cluster-flake-sync = {
          description = "Replicate the cluster flake repository from the UI leader";
          after = [ "network-online.target" ];
          wants = [ "network-online.target" ];
          serviceConfig = {
            Type = "oneshot";
            User = "root";
            ExecStart = "${sync}/bin/ojuny-cluster-flake-sync";
          };
        };
        systemd.timers.ojuny-cluster-flake-sync = {
          description = "Replicate the cluster flake repository from the UI leader";
          wantedBy = [ "timers.target" ];
          timerConfig = {
            OnBootSec = "1min";
            OnUnitActiveSec = cfg.replication.interval;
          };
        };
      };
    };
}
