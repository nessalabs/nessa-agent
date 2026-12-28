set -euo pipefail
# shellcheck source=/dev/null
. /etc/nessa/stack.env

fetch() {
  curl --fail --location --silent --show-error --retry 8 --retry-all-errors --output "$2" "$1"
}

install -d -m 0755 /opt/nessa
if [ "$(cat /opt/nessa/version 2>/dev/null || true)" != "$NESSA_VERSION" ]; then
  until dnf install -y zstd tar; do sleep 5; done
  work=$(mktemp -d)
  fetch "$NESSA_BUNDLE_URL" "$work/bundle.tar.zst"
  echo "$NESSA_BUNDLE_SHA256  $work/bundle.tar.zst" | sha256sum --check --status
  rm -rf "/opt/nessa/$NESSA_VERSION"
  install -d -m 0755 "/opt/nessa/$NESSA_VERSION"
  tar --zstd --extract --file "$work/bundle.tar.zst" --directory "/opt/nessa/$NESSA_VERSION"
  ln -sfn "/opt/nessa/$NESSA_VERSION" /opt/nessa/current
  echo "$NESSA_VERSION" > /opt/nessa/version
  rm -rf "$work"
fi

/opt/nessa/current/nessa deployment aws-gateway-setup > /opt/nessa/gateway-setup
bash /opt/nessa/gateway-setup
