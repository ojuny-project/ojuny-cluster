{
  flake.modules.nixos.cluster-provisioning-iso =
    { config, lib, pkgs, clusterMeta ? { }, ... }:
    let
      payload = {
        node = clusterMeta.hostname or "unassigned";
        role = clusterMeta.role or "node";
        overlayAddress = clusterMeta.address or "";
        masters = clusterMeta.masters or [ ];
      };
    in
    {
      networking.hostName = lib.mkDefault "ojuny-deploytarget";
      services.openssh.enable = true;
      environment.systemPackages = [ pkgs.git ];
      environment.etc."ojuny-cluster/deploytarget.json".text = builtins.toJSON payload;
      nix.settings.experimental-features = [
        "nix-command"
        "flakes"
      ];
    };
}
