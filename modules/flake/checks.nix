{
  self,
  inputs,
  lib,
  ...
}:
{
  perSystem =
    { pkgs, ... }:
    let
      root = ../..;
      host = self.nixosConfigurations.node-01;
      cfg = host.config;
      uiFixture = host.extendModules {
        modules = [
          {
            ojuny.cluster.ui.package = pkgs.writeScriptBin "ojuny-cluster-ui" ''
              #!/bin/sh
              exit 0
            '';
          }
        ];
      };
      uiCfg = uiFixture.config;
      expect = name: condition: lib.optionalString (!condition) (throw "check ${name} failed");
    in
    {
      checks.cluster-eval = pkgs.runCommand "check-cluster-eval" {
        nativeBuildInputs = [ pkgs.gnugrep ];
      } ''
        ${expect "role" (cfg.ojuny.cluster.role == "master")}
        ${expect "swarm" cfg.virtualisation.docker.enable}
        ${expect "overlay" (cfg.networking.wireguard.interfaces ? ojuny-cluster)}
        ${expect "topology" (builtins.isAttrs cfg.ojuny.cluster.topology)}
        ${expect "deploy host" (self.deploy.nodes.node-01.hostname == "10.44.0.1")}
        ${expect "deploy rollback" (self.deploy.nodes.node-01.magicRollback == true)}
        ${expect "ui service contract" (uiCfg.systemd.services ? ojuny-cluster-ui)}
        ${expect "ui exec" (lib.hasInfix "ojuny-cluster-ui" uiCfg.systemd.services.ojuny-cluster-ui.serviceConfig.ExecStart)}
        touch $out
      '';

      checks.template = pkgs.runCommand "check-template-static" {
        nativeBuildInputs = [ pkgs.python3 ];
      } ''
        python3 ${root}/scripts/check-template.py --root ${root} --static
        touch $out
      '';

      checks.module-shape = pkgs.runCommand "check-module-shape" {
        nativeBuildInputs = [
          pkgs.bash
          pkgs.gnugrep
        ];
      } ''
        bash ${root}/tests/check-module-shape.sh ${root}
        touch $out
      '';

      checks.no-secrets = pkgs.runCommand "check-no-secrets" {
        nativeBuildInputs = [
          pkgs.bash
          pkgs.gnugrep
        ];
      } ''
        bash ${root}/tests/check-no-secrets.sh ${root}
        touch $out
      '';

      checks.cluster-vm = import ../../tests/cluster-vm.nix { inherit self pkgs; };
    };
}
