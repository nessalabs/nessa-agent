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

tools="$(mktemp -d)"
ln -s /usr/bin/python3.9 "$tools/python3"
cat > "$tools/cc" <<'SHIM'
#!/bin/sh
for argument in "$@"; do
  case "$argument" in -c | -E | -S | -M | -MM) exec /usr/bin/cc -fPIC "$@" ;; esac
done
exec /usr/bin/cc "$@" -lrt
SHIM
chmod +x "$tools/cc"
export PATH="$tools:$PATH"

restore_ownership() {
  chown -R "$HOST_UID:$HOST_GID" target src-tauri/runtime .vendor 2>/dev/null || true
}
trap restore_ownership EXIT

ghostty_environment="$(scripts/terminal/ghostty.sh)"
eval "$ghostty_environment"
: "${PTY_RUNTIME_GHOSTTY_SOURCE:?}"
node scripts/desktop/prepare-linux.mjs
