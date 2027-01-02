#!/usr/bin/env python3
import argparse
import json
import os
import re
import shutil
import sys


def nix_string(value):
    return json.dumps(str(value).replace("${", "''${"), ensure_ascii=False)


def user_module(username, fullname, hashed_password, shell, version):
    shell_line = (
        "            shell = pkgs.{};\n".format(shell) if shell and shell != "bash" else ""
    )
    return """/*
  @menu
  displayname = "Users";
  icon = "avatar-default-symbolic";
  order = 10;
  description = "User Accounts";
  category = "01-Users";
*/

{{ self, ... }}:
{{
  flake.modules.nixos.users =
    {{ pkgs, ... }}:
    {{
      config = {{
        /* @option widget = "users"; label = "Accounts"; */
        users.users = {{
          {username} = {{
            isNormalUser = true;
            uid = 1000;
            description = {fullname};
            extraGroups = [ "networkmanager" "wheel" ];
            hashedPassword = {hashed_password};
            openssh.authorizedKeys.keys = [ ];
{shell_line}          }};
        }};
        ojuny.primaryUser = "{username}";
      }};
    }};
}}
""".format(
        username=username,
        fullname=nix_string(fullname),
        hashed_password=nix_string(hashed_password),
        shell_line=shell_line,
    )


def copy_template(template, root, force):
    template_real = os.path.realpath(template)
    root_real = os.path.realpath(root)
    if root_real == template_real or root_real.startswith(template_real + os.sep):
        raise RuntimeError("refusing to copy the template into itself")
    if os.path.exists(root) and os.listdir(root) and not force:
        raise RuntimeError("{} is not empty (pass --force)".format(root))
    os.makedirs(root, exist_ok=True)
    for entry in os.listdir(template):
        if entry == ".git":
            continue
        source = os.path.join(template, entry)
        target = os.path.join(root, entry)
        if os.path.isdir(source) and not os.path.islink(source):
            shutil.copytree(source, target, dirs_exist_ok=True, symlinks=True)
        else:
            shutil.copy2(source, target, follow_symlinks=False)


def update_node(root, hostname):
    nodes_root = root / "nodes"
    nodes = sorted(path for path in nodes_root.iterdir() if path.is_dir()) if nodes_root.exists() else []
    if not nodes:
        raise RuntimeError("no node directory under nodes/")
    node_dir = nodes[0]
    old = node_dir.name
    if old != hostname:
        target = nodes_root / hostname
        if target.exists():
            node_dir = target
        else:
            os.rename(node_dir, target)
            node_dir = target
    if old != hostname:
        for path in node_dir.glob("*.nix"):
            text = path.read_text(encoding="utf-8")
            text = text.replace(old + "-", hostname + "-")
            text = text.replace("." + old + "-", "." + hostname + "-")
            text = text.replace("nixosConfigurations." + old, "nixosConfigurations." + hostname)
            text = text.replace("nodes." + old, "nodes." + hostname)
            text = text.replace("nodeComponents." + old, "nodeComponents." + hostname)
            text = text.replace('"' + old + '"', nix_string(hostname))
            text = text.replace("`" + old + "`", "`" + hostname + "`")
            text = text.replace(old + '"', hostname + '"')
            text = text.replace(old + "-", hostname + "-")
            path.write_text(text, encoding="utf-8")
    host_path = node_dir / "host.nix"
    text = host_path.read_text(encoding="utf-8")
    text = re.sub(r'hostname = "[^"]*";', "hostname = {};".format(nix_string(hostname)), text, count=1)
    host_path.write_text(text, encoding="utf-8")


def update_configuration(root, values):
    path = root / "modules" / "pages" / "06-configuration.nix"
    if not path.is_file():
        return
    text = path.read_text(encoding="utf-8")
    replacements = {
        "networking.hostName": values.get("hostname"),
        "system.stateVersion": values.get("state_version"),
        "time.timeZone": values.get("timezone"),
        "i18n.defaultLocale": values.get("locale"),
        "console.keyMap": values.get("keymap"),
        "ojuny.repoPath": values.get("repo_path"),
        "ojuny.flakeUpstream": values.get("upstream_url"),
    }
    for option, value in replacements.items():
        if not value:
            continue
        pattern = re.escape(option) + r'\s*=\s*"[^"]*";'
        text = re.sub(pattern, '{} = {};'.format(option, nix_string(value)), text, count=1)
    path.write_text(text, encoding="utf-8")


def configure(args, root):
    update_node(root, args.hostname)
    update_configuration(
        root,
        {
            "hostname": args.hostname,
            "state_version": args.state_version,
            "timezone": args.timezone,
            "locale": args.locale,
            "keymap": args.keymap,
            "repo_path": args.clone_relative,
            "upstream_url": args.upstream_url,
        },
    )
    users_path = root / "modules" / "pages" / "01-users.nix"
    users_path.write_text(
        user_module(
            args.username,
            args.fullname if args.fullname is not None else args.username,
            args.hashed_password,
            args.shell,
            args.state_version,
        ),
        encoding="utf-8",
    )


def main():
    parser = argparse.ArgumentParser(description="Prepare an ojuny-cluster node for installation.")
    parser.add_argument("--root", required=True)
    parser.add_argument("--template", default=None)
    parser.add_argument("--username", required=True)
    parser.add_argument("--fullname", default=None)
    parser.add_argument("--hashed-password", default="!")
    parser.add_argument("--shell", choices=["zsh", "bash", "fish"], default=None)
    parser.add_argument("--hostname", required=True)
    parser.add_argument("--timezone", default=None)
    parser.add_argument("--locale", default=None)
    parser.add_argument("--keymap", default=None)
    parser.add_argument("--state-version", default="26.11")
    parser.add_argument("--clone-relative", default="repos/nix-flake")
    parser.add_argument(
        "--upstream-url",
        default=None,
        help="Template upstream URL written to ojuny.flakeUpstream when a configuration module is created.",
    )
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--non-interactive", action="store_true")
    parser.add_argument("--select", default=None)
    args = parser.parse_args()

    if not re.fullmatch(r"[a-z_][a-z0-9_-]*", args.username):
        parser.error("invalid username: {}".format(args.username))
    if not re.fullmatch(r"[A-Za-z0-9]([A-Za-z0-9-]*[A-Za-z0-9])?", args.hostname):
        parser.error("invalid hostname: {}".format(args.hostname))

    root = os.path.abspath(args.root)
    try:
        if args.template is not None:
            copy_template(args.template, root, args.force)
        configure(args, root)
    except (OSError, RuntimeError) as error:
        print("prepare-repo: {}".format(error), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
