#!/usr/bin/env bash
set -euo pipefail

root="${OJUNY_ROOT:-$PWD}"
out="$root/modules/pages/01-users.nix"
state_version="26.11"
force=0

while [ "$#" -gt 0 ]; do
  case "$1" in
  --force) force=1; shift ;;
  --username) username=$2; shift 2 ;;
  --fullname|--description) fullname=$2; shift 2 ;;
  --hashed-password) hashed_password=$2; shift 2 ;;
  --shell) shell=$2; shift 2 ;;
  --state-version) state_version=$2; shift 2 ;;
  *)
    echo "generate-user: unknown argument: $1" >&2
    exit 2
    ;;
  esac
done

if [ -e "$out" ] && [ "$force" -ne 1 ]; then
  echo "generate-user: refusing to overwrite $out (pass --force)" >&2
  exit 1
fi

username=${username:-}
if [ -z "$username" ]; then
  read -rp "Username [user]: " username
  username=${username:-user}
fi
fullname=${fullname:-Primary account}
hashed_password=${hashed_password:-!}
shell=${shell:-}
shell_line=""
if [ -n "$shell" ] && [ "$shell" != bash ]; then
  shell_line="            shell = pkgs.$shell;"
fi

cat >"$out" <<EOF
/*
  @menu
  displayname = "Users";
  icon = "avatar-default-symbolic";
  order = 10;
  description = "User Accounts";
  category = "01-Users";
*/

{ self, ... }:
{
  flake.modules.nixos.users =
    { pkgs, ... }:
    {
      config = {
        /* @option widget = "users"; label = "Accounts"; */
        users.users = {
          $username = {
            isNormalUser = true;
            uid = 1000;
            description = "$fullname";
            extraGroups = [ "networkmanager" "wheel" ];
            hashedPassword = "$hashed_password";
            openssh.authorizedKeys.keys = [ ];
$shell_line
          };
        };
        ojuny.primaryUser = "$username";
      };
    };
}
EOF

echo "generate-user: wrote $out"
