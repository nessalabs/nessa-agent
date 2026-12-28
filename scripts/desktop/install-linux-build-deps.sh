#!/usr/bin/env bash
set -euo pipefail
packages=(
  libwebkit2gtk-4.1-dev libgtk-3-dev
  libayatana-appindicator3-dev librsvg2-dev libxdo-dev "$@"
)
installed=true
for package in "${packages[@]}"; do
  if [ "$(dpkg-query -W -f='${db:Status-Status}' "$package" 2>/dev/null)" != installed ]; then
    installed=false
    break
  fi
done
if "$installed"; then
  echo 'Linux build dependencies are installed.'
  exit 0
fi
apt_options=(
  -o Acquire::Retries=3
  -o Acquire::http::Timeout=30
  -o Acquire::https::Timeout=30
)
for attempt in 1 2 3; do
  if sudo DEBIAN_FRONTEND=noninteractive timeout --kill-after=30s 5m apt-get "${apt_options[@]}" update; then
    break
  fi
  if [ "$attempt" -eq 3 ]; then
    echo "apt-get update failed on all three attempts" >&2
    exit 1
  fi
  sleep $((attempt * 15))
done
resolved=()
for package in "${packages[@]}"; do
  if [ "$package" = webkit2gtk-driver ]; then
    candidate="$(LC_ALL=C apt-cache policy webkit2gtk-driver | awk '/^  Candidate:/ { candidate=$2 } END { if (candidate != "") print candidate }')"
    if [ -z "$candidate" ] || [ "$candidate" = "(none)" ]; then
      resolved+=(webkitgtk-webdriver)
      continue
    fi
  fi
  resolved+=("$package")
done
sudo DEBIAN_FRONTEND=noninteractive timeout --kill-after=30s 45m apt-get "${apt_options[@]}" install -y \
  "${resolved[@]}"
