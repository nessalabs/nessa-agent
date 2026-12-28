#!/bin/sh
set -eu

archive="${1:?usage: install-aws.sh <archive>}"
here="$(cd "$(dirname "$0")" && pwd)"

if command -v cloud-init > /dev/null 2>&1; then
  cloud-init status --wait > /dev/null || true
fi
for unit in apt-daily.timer apt-daily-upgrade.timer apt-daily.service apt-daily-upgrade.service; do
  if systemctl cat "$unit" > /dev/null 2>&1; then
    systemctl stop "$unit" || true
  fi
done
for sources in /etc/apt/sources.list /etc/apt/sources.list.d/*.sources; do
  if [ -f "$sources" ]; then
    sed -i 's#http://[a-z0-9.-]*ports\.ubuntu\.com#https://ports.ubuntu.com#g' "$sources"
  fi
done
sh "$here/install.sh" "$archive"

for unit in ssh.service ssh.socket apt-daily.timer apt-daily-upgrade.timer \
            snap.amazon-ssm-agent.amazon-ssm-agent.service; do
  if systemctl cat "$unit" > /dev/null 2>&1; then
    systemctl disable "$unit"
  fi
done
rm -rf "$here" "$archive"
