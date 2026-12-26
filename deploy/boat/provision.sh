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
apt-get install -y --no-install-recommends ca-certificates curl
curl -fsS --retry 5 -o "$staged/payload.tar.gz" "$payload"
actual="$(sha256sum "$staged/payload.tar.gz" | cut -d ' ' -f 1)"
if [ "$actual" != "$expected" ]; then
  echo "the payload's sha256 is $actual, not $expected" >&2
  exit 1
fi
tar -xzf "$staged/payload.tar.gz" -C "$staged" ./install
sh "$staged/install/install.sh" "$staged/payload.tar.gz" "$staged/nessa-sandbox-boot"

rm -rf /etc/nessa /home/user/.nessa "$staged"
