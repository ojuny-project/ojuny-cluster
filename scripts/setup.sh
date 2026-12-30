#!/usr/bin/env bash
set -euo pipefail

default_clone_dir="${OJUNY_CLONE_DIR:-$HOME/repos/nix-flake}"
branch="${OJUNY_BRANCH:-}"

while [ "$#" -gt 0 ]; do
  case "$1" in
  --branch|-b)
    if [ "$#" -lt 2 ] || [ -z "$2" ]; then
      echo "setup: --branch needs a value" >&2
      exit 2
    fi
    branch="$2"
    shift 2
    ;;
  *)
    echo "setup: unknown argument: $1" >&2
    exit 2
    ;;
  esac
done

echo "Ojuny cluster template setup"
read -rp "Git URL of your fork: " fork_url
[ -n "${fork_url:-}" ] || { echo "setup: no URL given, aborting" >&2; exit 1; }

if [ -z "$branch" ]; then
  branches="$(git ls-remote --heads -- "$fork_url" 2>/dev/null | sed 's#.*refs/heads/##' | sort -u || true)"
  if [ -n "$branches" ]; then
    echo "Branches in your fork:"
    printf '%s\n' "$branches" | sed 's/^/  /'
  fi
  read -rp "Branch of your fork [repository default]: " branch
fi
if [ -n "$branch" ] && ! git check-ref-format --branch "$branch" >/dev/null 2>&1; then
  echo "setup: invalid branch: $branch" >&2
  exit 2
fi

read -rp "Location to clone into [$default_clone_dir]: " answer
clone_dir="${answer:-$default_clone_dir}"
if [ -e "$clone_dir" ]; then
  echo "setup: $clone_dir already exists" >&2
  exit 1
fi

mkdir -p "$(dirname "$clone_dir")"
if [ -n "$branch" ]; then
  git clone --branch "$branch" "$fork_url" "$clone_dir"
else
  git clone "$fork_url" "$clone_dir"
fi
export OJUNY_ROOT="$clone_dir"
export OJUNY_CLONE_PATH="$clone_dir"
cd "$clone_dir"

echo "==> generate-hw"
generate-hw --force
echo "==> generate-user"
generate-user --force
read -rp "Hostname [$(uname -n)]: " hostname
hostname="${hostname:-$(uname -n)}"
echo "==> create-new-system"
create-new-system --force --hostname="$hostname"

git add -A || true
echo "setup: done. Rebuild with: nixos-rebuild boot --flake $clone_dir#$hostname"
