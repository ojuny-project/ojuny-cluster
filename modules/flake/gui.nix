{
  self,
  inputs,
  lib,
  ...
}:
{
  perSystem =
    { pkgs, self', ... }:
    let
      runtimePath = lib.makeBinPath (
        [
          pkgs.nix
          pkgs.git
          pkgs.util-linux
          pkgs.sops
          pkgs.openssh
          pkgs.coreutils
          pkgs.bash
          pkgs.iputils
          pkgs.nixd
          pkgs.xdg-utils
        ]
        ++ lib.optional (pkgs ? pamtester) pkgs.pamtester
      );

      gui = pkgs.stdenv.mkDerivation {
        pname = "ojuny-cluster-gui";
        version = "0.1.0";
        src = ../../gui;
        nativeBuildInputs = [ pkgs.rustc ];
        buildPhase = ''
          runHook preBuild
          rustc --edition 2021 -O server/src/main.rs -o ojuny-cluster-gui
          runHook postBuild
        '';
        installPhase = ''
          runHook preInstall
          install -Dm755 ojuny-cluster-gui "$out/bin/ojuny-cluster-gui"
          runHook postInstall
        '';
      };

      codemirrorJs = pkgs.fetchurl {
        url = "https://cdn.jsdelivr.net/npm/codemirror@5.65.16/lib/codemirror.js";
        hash = "sha256-BkTmQYxBKclYS5t3K4uL2wtPurHv2Eipi68f4Uc4HyI=";
      };
      codemirrorCss = pkgs.fetchurl {
        url = "https://cdn.jsdelivr.net/npm/codemirror@5.65.16/lib/codemirror.css";
        hash = "sha256-60lOqXLSZh74b39qxlbdZ4bXIeScnBtG4euWfktvm/M=";
      };

      engineBridge = pkgs.rustPlatform.buildRustPackage {
        pname = "ojuny-cluster-engine-bridge";
        version = "0.1.0";
        src = inputs.nix-web-gui;
        cargoLock = {
          lockFile = inputs.nix-web-gui + "/Cargo.lock";
          outputHashes = {
            "nix-settings-gui-0.1.0" = "sha256-UbhpmfFukrZYkhijqJR0xfawdMioJb6i063VlWHiftE=";
          };
        };
        nativeBuildInputs = [
          pkgs.pkg-config
          pkgs.rustPlatform.bindgenHook
        ];
        buildInputs = [
          pkgs.glib
          pkgs.gtk4
          pkgs.libadwaita
          pkgs.openssl
          pkgs.pam
        ];
        LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
        BINDGEN_EXTRA_CLANG_ARGS = "-I${pkgs.lib.getDev pkgs.pam}/include -I${pkgs.glibc.dev}/include";
        preBuild = ''
          mkdir -p engine/examples
          cp ${../../gui/engine-bridge/ojuny_bridge.rs} engine/examples/ojuny_bridge.rs
        '';
        doCheck = false;
        buildPhase = ''
          runHook preBuild
          cargo build --release --offline -p nix-web-gui-engine --example ojuny_bridge
          runHook postBuild
        '';
        installPhase = ''
          runHook preInstall
          target_dir="''${CARGO_TARGET_DIR:-/build/source/target}"
          if [ ! -f "$target_dir/release/examples/ojuny_bridge" ]; then
            target_dir="/build/source/target"
          fi
          mkdir -p $out/bin
          install -Dm755 "$target_dir/release/examples/ojuny_bridge" $out/bin/ojuny-cluster-engine-bridge
          runHook postInstall
        '';
      };

      installed = pkgs.stdenv.mkDerivation {
        pname = "ojuny-cluster-gui-installed";
        version = "0.1.0";
        nativeBuildInputs = [ pkgs.makeWrapper ];
        buildCommand = ''
          mkdir -p "$out/bin"
          makeWrapper ${gui}/bin/ojuny-cluster-gui "$out/bin/ojuny-cluster-gui" \
            --prefix PATH : ${runtimePath} \
            --set OJUNY_CLUSTER_GUI_BIN ${gui}/bin/ojuny-cluster-gui \
            --set OJUNY_CLUSTER_CODEMIRROR_JS ${codemirrorJs} \
            --set OJUNY_CLUSTER_CODEMIRROR_CSS ${codemirrorCss} \
            --set OJUNY_CLUSTER_ENGINE_BRIDGE ${engineBridge}/bin/ojuny-cluster-engine-bridge
        '';
      };

      runner = pkgs.writeShellScriptBin "ojuny-cluster-gui-run" ''
        exec ${installed}/bin/ojuny-cluster-gui run "$@"
      '';

      app = description: program: {
        type = "app";
        inherit program;
        meta.description = description;
      };
    in
    {
      packages.ojuny-cluster-gui = installed;
      packages.ojuny-cluster-gui-run = runner;

      apps = {
        default = app "Run the Ojuny cluster GUI against a writable flake" "${runner}/bin/ojuny-cluster-gui-run";
        ojuny-cluster-gui = app "Ojuny cluster GUI service binary" "${installed}/bin/ojuny-cluster-gui";
        ojuny-cluster-gui-run = app "Run the Ojuny cluster GUI against the working tree" "${runner}/bin/ojuny-cluster-gui-run";
      };

      checks.gui-package = pkgs.runCommand "check-gui-package" { } ''
        test -x ${installed}/bin/ojuny-cluster-gui
        test -x ${runner}/bin/ojuny-cluster-gui-run
        touch $out
      '';

      checks.gui-frontend = pkgs.runCommand "check-gui-frontend" {
        nativeBuildInputs = [
          pkgs.bash
          pkgs.gnugrep
        ];
      } ''
        bash ${../../tests/gui-frontend-check.sh} ${lib.cleanSource ../../.}
        touch $out
      '';

      checks.gui-vm = import ../../tests/gui-vm.nix { inherit self pkgs; };

      checks.gui-browser = pkgs.runCommand "check-gui-browser" {
        nativeBuildInputs = [
          pkgs.bash
          pkgs.chromium
          pkgs.coreutils
          pkgs.dejavu_fonts
          pkgs.gnugrep
          pkgs.gnused
        ];
      } ''
        bash ${../../tests/gui-browser.sh} ${installed}/bin/ojuny-cluster-gui ${lib.cleanSource ../../.} ${pkgs.chromium}/bin/chromium ${pkgs.dejavu_fonts}/share/fonts
        touch $out
      '';

      checks.gui-smoke = pkgs.runCommand "check-gui-smoke" {
        nativeBuildInputs = [
          pkgs.bash
          pkgs.curl
          pkgs.coreutils
          pkgs.gnugrep
          pkgs.gnused
        ];
      } ''
        bash ${../../tests/gui-smoke.sh} ${installed}/bin/ojuny-cluster-gui ${lib.cleanSource ../../.}
        touch $out
      '';
    };
}
