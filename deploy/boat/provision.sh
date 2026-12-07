#!/bin/sh
set -eu

payload="${1:?usage: provision.sh <payload url> <payload sha256>}"
expected="${2:?usage: provision.sh <payload url> <payload sha256>}"
staged=/tmp/nessa-image

if [ ! -d /run/systemd/system ]; then
  echo "this Boat machine does not boot with systemd; the runner unit cannot start" >&2
  exit 1
fi

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends ca-certificates curl nftables tini

curl -fsS --retry 5 -o "$staged/payload.tar.gz" "$payload"
actual="$(sha256sum "$staged/payload.tar.gz" | cut -d ' ' -f 1)"
if [ "$actual" != "$expected" ]; then
  echo "the payload's sha256 is $actual, not $expected" >&2
  exit 1
fi
tar --no-overwrite-dir -xzf "$staged/payload.tar.gz" -C /
ln -sf ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm
ln -sf ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx

install -m 0755 -o root -g root "$staged/nessa-sandbox-boot" /opt/nessa/bin/nessa-sandbox-boot
install -m 0644 -o root -g root "$staged/nessa-sandbox-runner.service" \
  /etc/systemd/system/nessa-sandbox-runner.service

for path in /opt/nessa/agents/claude/claude-agent-acp /opt/nessa/agents/codex/codex-acp \
            /opt/nessa/bin/nessa-token-helper /opt/nessa/bin/nessa-git-credential \
            /opt/nessa/bin/nessa-mcp-stand-in /opt/nessa/bin/nessa-sandbox-boot \
            /usr/local/bin/nessa-sandbox-runner; do
  test -x "$path" || { echo "missing $path" >&2; exit 1; }
done
mkdir -p /tmp/digest/workspace /tmp/digest/var/lib/nessa-runner/native
nessa-sandbox-runner digest --root /tmp/digest > /dev/null
rm -rf /tmp/digest
/usr/local/bin/node --version > /dev/null

rm -rf /etc/nessa /home/user/.nessa "$staged" /var/lib/apt/lists/*
systemctl daemon-reload
systemctl enable nessa-sandbox-runner.service
