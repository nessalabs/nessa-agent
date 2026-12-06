#!/bin/sh
# Runs as root on the AMI build instance (sandbox.pkr.hcl). The scratch volume
# holds the source, Docker's data and the Rust build, so none of it lands on
# the root disk the AMI is made from.
set -eu

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends \
  ca-certificates curl git nftables tini jq docker.io

scratch="$(lsblk -dnpo NAME,TYPE | awk '$2 == "disk" { print $1 }' | while read -r disk; do
  if [ -z "$(lsblk -nro MOUNTPOINT "$disk" | tr -d '[:space:]')" ] &&
     [ "$(lsblk -nro NAME "$disk" | wc -l)" -eq 1 ]; then
    echo "$disk"
    break
  fi
done)"
if [ -z "$scratch" ]; then
  echo "the scratch volume is not attached" >&2
  exit 1
fi
mkfs.ext4 -q "$scratch"
mkdir -p /mnt/build
mount "$scratch" /mnt/build

systemctl stop docker.service docker.socket
mkdir -p /etc/docker /mnt/build/docker /mnt/build/src
printf '{"data-root":"/mnt/build/docker"}\n' > /etc/docker/daemon.json
systemctl start docker.service

tar -xzf /tmp/nessa-source.tar.gz -C /mnt/build/src
docker build -f /mnt/build/src/deploy/sandbox-image/Dockerfile -t nessa-sandbox:ami /mnt/build/src

docker image inspect --format '{{.Id}}' nessa-sandbox:ami > /tmp/nessa-image-id
chmod 0644 /tmp/nessa-image-id

container="$(docker create nessa-sandbox:ami)"
docker cp "$container:/opt/nessa" /opt/nessa
docker cp "$container:/usr/local/bin/nessa-sandbox-runner" /usr/local/bin/nessa-sandbox-runner
docker cp "$container:/usr/local/bin/node" /usr/local/bin/node
docker cp "$container:/usr/local/lib/node_modules" /usr/local/lib/node_modules
docker rm "$container"
ln -sf ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm
ln -sf ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx

install -m 0755 -o root -g root /tmp/nessa-sandbox-boot /opt/nessa/bin/nessa-sandbox-boot
install -m 0644 -o root -g root /tmp/nessa-sandbox-runner.service \
  /etc/systemd/system/nessa-sandbox-runner.service

for path in /opt/nessa/agents/claude/claude-agent-acp /opt/nessa/agents/codex/codex-acp \
            /opt/nessa/bin/nessa-token-helper /opt/nessa/bin/nessa-git-credential \
            /opt/nessa/bin/nessa-mcp-stand-in /opt/nessa/bin/nessa-sandbox-boot; do
  test -x "$path" || { echo "missing $path" >&2; exit 1; }
done
mkdir -p /tmp/digest/workspace /tmp/digest/var/lib/nessa-runner/native
nessa-sandbox-runner digest --root /tmp/digest > /dev/null
rm -rf /tmp/digest
node --version > /dev/null

systemctl stop docker.service docker.socket
umount /mnt/build
rmdir /mnt/build
apt-get purge -y docker.io
apt-get autoremove -y --purge
rm -rf /etc/docker /var/lib/docker /var/lib/containerd /var/lib/apt/lists/* \
  /tmp/nessa-source.tar.gz /tmp/nessa-sandbox-boot /tmp/nessa-sandbox-runner.service

systemctl disable ssh.service
systemctl enable nessa-sandbox-runner.service
