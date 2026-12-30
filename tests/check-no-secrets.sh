#!/usr/bin/env bash
set -euo pipefail

root=${1:?usage: check-no-secrets.sh <root>}
status=0

if grep -R -n --exclude-dir=.git --exclude-dir=tests -F 'AGE-SECRET-KEY-' "$root"; then
  echo "secret material found: age secret key" >&2
  status=1
fi

if grep -R -n --exclude-dir=.git --exclude-dir=tests -F 'PRIVATE KEY-----' "$root"; then
  echo "secret material found: private key" >&2
  status=1
fi

exit "$status"
