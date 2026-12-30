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
      nodes = self.cluster.nodes or { };
      masterAddress =
        let
          masters = lib.filterAttrs (_: node: (node.role or "") == "master") nodes;
          first = lib.head (lib.attrNames masters ++ [ "node-01" ]);
        in
        (nodes.${first}.address or "10.44.0.1");
      deploytarget = inputs.nixpkgs.lib.nixosSystem {
        system = pkgs.stdenv.hostPlatform.system;
        specialArgs = {
          clusterMeta = {
            masterUrl = "http://${masterAddress}:8787";
          };
        };
        modules = [
          "${inputs.nixpkgs.outPath}/nixos/modules/installer/cd-dvd/installation-cd-minimal.nix"
          self.modules.nixos.cluster-deploytarget
        ];
      };
    in
    {
      packages.cluster-deploy-iso = deploytarget.config.system.build.isoImage;
    };
}
