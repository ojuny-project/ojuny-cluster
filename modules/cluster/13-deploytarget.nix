{
  flake.modules.nixos.cluster-deploytarget =
    { config, lib, pkgs, clusterMeta ? { }, ... }:
    let
      masterUrl = clusterMeta.masterUrl or "http://10.44.0.1:8787";
      agent = pkgs.writeShellApplication {
        name = "ojuny-cluster-provision-agent";
        runtimeInputs = [
          pkgs.curl
          pkgs.coreutils
          pkgs.gnused
          pkgs.nixos-install-tools
          pkgs.gnutar
          pkgs.gzip
          pkgs.python3
          pkgs.util-linux
        ];
        text = builtins.readFile ../../scripts/provision-agent.sh;
      };
    in
    {
      networking.hostName = lib.mkDefault "cluster-deploy";
      services.openssh.enable = true;
      environment.etc."ojuny-cluster/master-url".text = masterUrl;
      systemd.services.ojuny-cluster-provision = {
        description = "Register this deploytarget with the Ojuny cluster";
        wantedBy = [ "multi-user.target" ];
        after = [
          "network-online.target"
          "nix-daemon.service"
        ];
        wants = [ "network-online.target" ];
        serviceConfig = {
          Type = "oneshot";
          RemainAfterExit = true;
          ExecStart = "${agent}/bin/ojuny-cluster-provision-agent";
        };
      };
    };
}
