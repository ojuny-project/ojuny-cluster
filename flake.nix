{
  description = "Ojuny cluster - cluster template for ojuny nodes";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

    flake-parts.url = "github:hercules-ci/flake-parts";

    import-tree.url = "github:vic/import-tree";

    sops-nix = {
      url = "github:Mic92/sops-nix";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    deploy-rs = {
      url = "github:serokell/deploy-rs";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    nix-web-gui = {
      url = "github:ojuny-project/nix-web-gui/1720b7078cc9004c2c3e15b86a28c7506775d8e0";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    vgit = {
      url = "github:ojuny-project/vgit";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    gerbil = {
      url = "github:fosrl/gerbil";
      flake = false;
    };
  };

  outputs =
    inputs@{ ... }:
    inputs.flake-parts.lib.mkFlake { inherit inputs; } {
      imports = [
        (inputs.import-tree ./modules)
        (inputs.import-tree ./nodes)
        (inputs.import-tree ./users)
        (inputs.import-tree ./services)
        (inputs.import-tree ./shares)
        inputs.flake-parts.flakeModules.modules
      ];

      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
    };
}
