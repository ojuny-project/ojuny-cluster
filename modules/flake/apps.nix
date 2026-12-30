{
  inputs,
  lib,
  ...
}:
{
  perSystem =
    { pkgs, ... }:
    let
      system = pkgs.stdenv.hostPlatform.system;

      generateHw = pkgs.writeShellApplication {
        name = "generate-hw";
        runtimeInputs = [
          pkgs.python3
          pkgs.nixos-install-tools
          pkgs.nixos-facter
          pkgs.coreutils
          pkgs.gnused
          pkgs.gnugrep
          pkgs.util-linux
          pkgs.sudo
        ];
        text = builtins.readFile ../../scripts/generate-hw.sh;
      };

      prepareRepo = pkgs.writeShellApplication {
        name = "prepare-repo";
        runtimeInputs = [
          pkgs.python3
          pkgs.coreutils
        ];
        text = ''
          exec python3 ${../../scripts/prepare-repo.py} "$@"
        '';
      };

      regenerateHardware = pkgs.writeShellApplication {
        name = "regenerate-hardware";
        runtimeInputs = [
          pkgs.bash
          pkgs.coreutils
          pkgs.gnugrep
          pkgs.gnused
          pkgs.python3
          pkgs.util-linux
        ];
        text = ''
          export OJUNY_GENERATE_HW="${generateHw}/bin/generate-hw"
          ${builtins.readFile ../../scripts/regenerate-hardware.sh}
        '';
      };

      generateUser = pkgs.writeShellApplication {
        name = "generate-user";
        runtimeInputs = [
          pkgs.bash
          pkgs.coreutils
        ];
        text = builtins.readFile ../../scripts/generate-user.sh;
      };

      createNewSystem = pkgs.writeShellApplication {
        name = "create-new-system";
        runtimeInputs = [
          pkgs.bash
          pkgs.coreutils
          pkgs.gnused
        ];
        text = builtins.readFile ../../scripts/create-new-system.sh;
      };

      seedHome = pkgs.writeShellApplication {
        name = "seed-home";
        runtimeInputs = [ pkgs.python3 ];
        text = ''
          exec python3 ${../../scripts/seed-home.py} "$@"
        '';
      };

      checkTemplate = pkgs.writeShellApplication {
        name = "check-template";
        runtimeInputs = [
          pkgs.python3
          pkgs.nix
        ];
        text = ''
          export PYTHONPATH=${../../scripts}''${PYTHONPATH:+:$PYTHONPATH}
          exec python3 ${../../scripts}/check-template.py --root ${../../.} "$@"
        '';
      };

      setup = pkgs.writeShellApplication {
        name = "setup";
        runtimeInputs = [
          pkgs.bash
          pkgs.coreutils
          pkgs.git
          pkgs.gnused
          pkgs.nixos-install-tools
          pkgs.nixos-facter
          pkgs.python3
          generateHw
          generateUser
          createNewSystem
        ];
        text = builtins.readFile ../../scripts/setup.sh;
      };

      deployPackage = inputs.deploy-rs.packages.${system}.default;
      deployTool = pkgs.writeShellScriptBin "ojuny-cluster-deploy" ''
        export OJUNY_CLUSTER_DEPLOY_BIN=${lib.escapeShellArg "${deployPackage}/bin/deploy"}
        ${builtins.readFile ../../scripts/cluster-deploy.sh}
      '';
      scaffoldTool = pkgs.writeShellScriptBin "ojuny-cluster-scaffold-node" ''
        ${builtins.readFile ../../scripts/scaffold-node.sh}
      '';
    in
    {
      apps = {
        generate-hw = {
          type = "app";
          program = "${generateHw}/bin/generate-hw";
        };
        prepare-repo = {
          type = "app";
          program = "${prepareRepo}/bin/prepare-repo";
        };
        regenerate-hardware = {
          type = "app";
          program = "${regenerateHardware}/bin/regenerate-hardware";
        };
        generate-user = {
          type = "app";
          program = "${generateUser}/bin/generate-user";
        };
        create-new-system = {
          type = "app";
          program = "${createNewSystem}/bin/create-new-system";
        };
        seed-home = {
          type = "app";
          program = "${seedHome}/bin/seed-home";
        };
        check = {
          type = "app";
          program = "${checkTemplate}/bin/check-template";
        };
        setup = {
          type = "app";
          program = "${setup}/bin/setup";
        };
        cluster-deploy = {
          type = "app";
          program = "${deployTool}/bin/ojuny-cluster-deploy";
        };
        scaffold-node = {
          type = "app";
          program = "${scaffoldTool}/bin/ojuny-cluster-scaffold-node";
        };
      };
    };
}
