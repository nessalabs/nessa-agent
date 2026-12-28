#!/bin/sh
set -eu

archive="${1:?usage: install.sh <archive> [boot script]}"
here="$(cd "$(dirname "$0")" && pwd)"
boot="${2:-$here/nessa-sandbox-boot}"

export DEBIAN_FRONTEND=noninteractive
tries=0
until apt-get update; do
  tries=$((tries + 1))
  [ "$tries" -lt 10 ] || { echo "the package lists could not be read" >&2; exit 1; }
  sleep 10
done
apt-get -o DPkg::Lock::Timeout=300 install -y --no-install-recommends ca-certificates curl git nftables tini

tar --no-overwrite-dir --exclude=./install -xzf "$archive" -C /
ln -sf ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm
ln -sf ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx
install -m 0755 -o root -g root "$boot" /opt/nessa/bin/nessa-sandbox-boot
install -m 0644 -o root -g root "$here/nessa-sandbox-runner.service" \
  /etc/systemd/system/nessa-sandbox-runner.service

for path in /opt/nessa/agents/claude/claude-agent-acp /opt/nessa/agents/codex/codex-acp \
            /opt/nessa/bin/nessa-token-helper /opt/nessa/bin/nessa-git-credential \
            /opt/nessa/bin/nessa-mcp-stand-in /opt/nessa/bin/nessa-sandbox-boot \
            /usr/local/bin/nessa-sandbox-runner; do
  test -x "$path" || { echo "missing $path" >&2; exit 1; }
done
digest="$(mktemp -d)"
mkdir -p "$digest/workspace" "$digest/var/lib/nessa-runner/native"
/usr/local/bin/nessa-sandbox-runner digest --root "$digest" > /dev/null
rm -rf "$digest"
/usr/local/bin/node --version > /dev/null

rm -rf /var/lib/apt/lists/*
systemctl enable nessa-sandbox-runner.service
