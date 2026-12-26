#!/bin/sh
set -eu

archive="${1:?usage: pack.sh <archive.tar.gz>}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

docker build -f "$here/Dockerfile" -t nessa-sandbox:pack "$root"
container="$(docker create nessa-sandbox:pack)"
mkdir -p "$work/install" "$work/opt" "$work/usr/local/bin" "$work/usr/local/lib"
docker cp "$container:/opt/nessa" "$work/opt/nessa"
docker cp "$container:/usr/local/bin/nessa-sandbox-runner" "$work/usr/local/bin/"
docker cp "$container:/usr/local/bin/node" "$work/usr/local/bin/"
docker cp "$container:/usr/local/lib/node_modules" "$work/usr/local/lib/node_modules"
docker rm "$container" > /dev/null
cp "$here/install.sh" "$here/nessa-sandbox-runner.service" \
  "$root/deploy/aws/sandbox/nessa-sandbox-boot" "$root/deploy/aws/sandbox/install-aws.sh" "$work/install/"
chmod 0755 "$work" "$work/install" "$work/opt" "$work/usr" "$work/usr/local" \
  "$work/usr/local/bin" "$work/usr/local/lib"

tar --create --file=- --directory="$work" --format=posix \
  --pax-option=exthdr.name=%d/PaxHeaders/%f,delete=atime,delete=ctime \
  --sort=name --mtime="@$(git -C "$root" log -1 --format=%ct)" \
  --owner=0 --group=0 --numeric-owner --mode=go-w \
  ./install ./opt ./usr | gzip -n -9 > "$archive"
