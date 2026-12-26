#!/bin/sh
set -eu

archive="$(realpath "${1:?usage: install-test.sh <archive>}")"

docker run --rm -v "$archive:/image.tar.gz:ro" ubuntu:24.04 sh -c '
  set -eu
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y -qq --no-install-recommends ca-certificates systemd > /dev/null
  mkdir /build
  cd /build
  cp /image.tar.gz .
  tar -xzf image.tar.gz ./install
  sh install/install-aws.sh "$PWD/image.tar.gz"
  [ -z "$(ls)" ] || { echo "the build left files behind" >&2; exit 1; }
  systemctl is-enabled nessa-sandbox-runner.service
  npm --version
  [ "$(stat -c "%a %U" / /usr /usr/local /opt | sort -u)" = "755 root" ] || {
    echo "the archive changed a system folder" >&2
    exit 1
  }'
