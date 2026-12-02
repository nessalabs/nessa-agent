#!/usr/bin/env bash
set -euo pipefail

: "${HOST_UID:?}" "${HOST_GID:?}"
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

dnf install -y -q --setopt=install_weak_deps=False \
  gcc gcc-c++ make git xz tar findutils python39 \
  perl-IPC-Cmd perl-FindBin perl-File-Compare perl-File-Copy perl-Time-Piece
ldd --version | head -n 1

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

eval "$(scripts/terminal/ghostty.sh)"
node scripts/desktop/prepare-linux.mjs
