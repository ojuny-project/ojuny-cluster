#!/usr/bin/env python3
import argparse
import json
import os
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description="Seed nix-settings-gui configuration.")
    parser.add_argument("--home", required=True)
    parser.add_argument("--flake-path", required=True)
    parser.add_argument("--username", required=True)
    parser.add_argument("--hostname", required=True)
    parser.add_argument("--shell", required=True)
    args = parser.parse_args()

    target = Path(args.home) / ".config" / "nix-settings-gui" / "config.json"
    target.parent.mkdir(parents=True, exist_ok=True)
    payload = {
        "flake_path": args.flake_path,
        "rebuild_command": "sudo ojuny rebuild",
    }
    target.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
