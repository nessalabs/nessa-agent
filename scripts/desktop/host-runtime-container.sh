#!/usr/bin/env bash
set -euo pipefail

: "${HOST_UID:?}" "${HOST_GID:?}"
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

dnf install -y -q --setopt=install_weak_deps=False \
  gcc gcc-c++ make git xz tar findutils python39 \
  curl perl perl-IPC-Cmd patch libatomic
ldd --version | sed -n 1p

export PATH="/opt/node/bin:$HOME/.cargo/bin:$PATH"
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
  sh -s -- -y --profile minimal --default-toolchain stable
rustc -vV

python_bin="$(mktemp -d)"
ln -s /usr/bin/python3.9 "$python_bin/python3"
export PATH="$python_bin:$PATH"

restore_ownership() {
  chown -R "$HOST_UID:$HOST_GID" target src-tauri/runtime .vendor 2>/dev/null || true
}
trap restore_ownership EXIT

ghostty_environment="$(scripts/terminal/ghostty.sh)"
eval "$ghostty_environment"
: "${PTY_RUNTIME_GHOSTTY_SOURCE:?}"
node scripts/desktop/prepare-linux.mjs
