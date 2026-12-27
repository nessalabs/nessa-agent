#!/bin/sh
set -eu
tree=$(cargo tree -p nessa-server --features nessa-server/terminals -e features -i pty-runtime)
printf '%s\n' "$tree"
if printf '%s\n' "$tree" | grep -q 'feature "ghostty"'; then
  echo "nessa-server enables pty-runtime's ghostty feature" >&2
  exit 1
fi
