#!/usr/bin/env python3
"""Discover Ojuny template files by the flake module they declare."""

import os
import re
from pathlib import Path

SKIP_DIRS = {".git", "result", "target", "node_modules", "__pycache__"}


def nix_files(root):
    root = Path(root)
    for current, dirs, files in os.walk(root):
        dirs[:] = [name for name in dirs if name not in SKIP_DIRS and not name.startswith(".")]
        for name in files:
            if name.endswith(".nix"):
                yield Path(current) / name


def find_modules(root, name, kind="nixos"):
    pattern = re.compile(
        r"(?<![\w.])(?:flake\s*\.\s*)?modules\s*\.\s*" + re.escape(kind) + r"\s*\.\s*\"?"
        + re.escape(name) + r"\"?\s*="
    )
    found = []
    for path in nix_files(root):
        try:
            text = Path(path).read_text(encoding="utf-8")
        except OSError:
            continue
        if pattern.search(text):
            found.append(Path(path))
    return sorted(found)


def find_hosts(root):
    pattern = re.compile(r"(?<![\w.])(?:flake\s*\.\s*)?nixosConfigurations\s*\.\s*\"?([A-Za-z0-9._-]+)\"?\s*=")
    found = {}
    for path in nix_files(root):
        try:
            text = Path(path).read_text(encoding="utf-8")
        except OSError:
            continue
        if "flake" not in text:
            continue
        for match in pattern.finditer(text):
            found.setdefault(match.group(1), []).append(str(path))
    return {host: sorted(paths) for host, paths in sorted(found.items())}


def find_file(root, name):
    return sorted(Path(root).rglob(name))
