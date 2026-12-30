{ self, inputs, ... }:
{
  flake.modules.nixos.cluster-secrets =
    { config, lib, pkgs, ... }:
    let
      cfg = config.ojuny.cluster;
      directory = cfg.secrets.directory;
      entries = if builtins.pathExists directory then builtins.readDir directory else { };
      files = lib.filterAttrs (
        name: type: type == "regular" && (lib.hasSuffix ".yaml" name || lib.hasSuffix ".yml" name)
      ) entries;
      mkSecret =
        file:
        let
          name = lib.removeSuffix ".yaml" (lib.removeSuffix ".yml" file);
        in
        lib.nameValuePair name {
          sopsFile = directory + "/${file}";
          format = "yaml";
          key = name;
        };
    in
    {
      imports = [ inputs.sops-nix.nixosModules.sops ];

      config = lib.mkIf (cfg.enable && cfg.secrets.enable) {
        sops.age.keyFile = cfg.secrets.ageKeyFile;
        sops.secrets = lib.listToAttrs (map mkSecret (lib.attrNames files));
      };
    };
}
