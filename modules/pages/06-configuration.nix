/*
  @menu
  displayname = "System";
  icon = "computer-symbolic";
  order = 10;
  description = "Host identity, locale, time and repository path";
  category = "02-Core";
*/

{ self, ... }:
{
  flake.modules.nixos.system-configuration =
    { lib, config, ... }:
    {
      options.ojuny.repoPath = lib.mkOption {
        type = lib.types.str;
        default = "repos/nix-flake";
        description = "Path to the installed flake, relative to the primary user's home or absolute.";
      };

      options.ojuny.flakeUpstream = lib.mkOption {
        type = lib.types.str;
        default = "";
        description = "Upstream repository URL declared by this template. Projected to /etc/ojuny/flake-upstream when non-empty; every template sets its own value in its generated configuration module.";
      };

      options.ojuny.primaryUser = lib.mkOption {
        type = lib.types.str;
        default = "user";
        description = "Primary user account.";
      };

      config = {
        /* @option widget = "text"; label = "Hostname"; group = "Identity"; */
        networking.hostName = "ojuny";
        /* @option widget = "dropdown"; label = "Time zone"; group = "Time and locale"; choices = [ "UTC" "Europe/Amsterdam" "Europe/London" "Europe/Berlin" "America/New_York" "America/Los_Angeles" "Asia/Tokyo" "Australia/Sydney" ]; */
        time.timeZone = "UTC";
        /* @option widget = "text"; label = "Default locale"; group = "Time and locale"; */
        i18n.defaultLocale = "en_US.UTF-8";
        /* @option widget = "dropdown"; label = "Console keymap"; group = "Keyboard"; choices = [ "us" "uk" "de" "fr" "es" "nl" "dvorak" ]; */
        console.keyMap = "us";
        /* @option widget = "text"; label = "Repository path"; group = "Paths"; advanced = true; */
        ojuny.repoPath = "repos/nix-flake";

        ojuny.flakeUpstream = "https://github.com/ojuny-project/ojuny-cluster";

        environment.etc."ojuny/flake-upstream" = lib.mkIf (config.ojuny.flakeUpstream != "") {
          text = config.ojuny.flakeUpstream + "\n";
          mode = "0644";
        };

        system.stateVersion = "26.11";
        system.nixos.distroName = "Ojuny";
        system.nixos.distroId = "ojuny";

        nix.settings.experimental-features = [
          "nix-command"
          "flakes"
        ];
      };
    };
}
