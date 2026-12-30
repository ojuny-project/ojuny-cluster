{
  flake.modules.nixos.cluster-ui =
    { config, lib, ... }:
    let
      cfg = config.ojuny.cluster;
      uiEnabled = cfg.enable && cfg.role == "master" && cfg.ui.enable;
    in
    {
      config = lib.mkIf uiEnabled {
        security.pam.services.${cfg.ui.pamService} = { };

        users.groups.${cfg.ui.user} = { };

        users.users.${cfg.ui.user} = {
          isSystemUser = true;
          group = cfg.ui.user;
          home = cfg.ui.stateDir;
          createHome = true;
        };

        systemd.services.ojuny-cluster-ui = lib.mkIf (cfg.ui.package != null) {
          description = "Ojuny cluster webUI";
          wantedBy = [ "multi-user.target" ];
          after = [
            "network.target"
            "ojuny-cluster-swarm.service"
          ];
          serviceConfig = {
            ExecStart = lib.concatStringsSep " " [
              "${cfg.ui.package}/bin/ojuny-cluster-gui"
              "service"
              "--flake-path ${cfg.flakePath}"
              "--bind ${cfg.ui.listenAddress}"
              "--port ${toString cfg.ui.port}"
              "--pam-service ${cfg.ui.pamService}"
              "--state-dir ${cfg.ui.stateDir}"
            ];
            Restart = "on-failure";
            StateDirectory = "ojuny-cluster/ui";
            Environment = [
              "PORT=${toString cfg.ui.port}"
              "BIND_ADDRESS=${cfg.ui.listenAddress}"
              "PAM_SERVICE=${cfg.ui.pamService}"
              "CLUSTER_FLAKE_PATH=${cfg.flakePath}"
              "CLUSTER_STATE_DIR=${cfg.ui.stateDir}"
            ];
          };
        };
      };
    };
}
