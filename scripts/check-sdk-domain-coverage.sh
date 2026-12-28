#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
root=$(pwd -P)
workspace_target="$root/target"

if [ -n "${NESSA_SDK_COVERAGE_TARGET:-}" ]; then
  created=0
  if [ ! -d "$NESSA_SDK_COVERAGE_TARGET" ]; then
    created=1
  fi
  mkdir -p -- "$NESSA_SDK_COVERAGE_TARGET"
  coverage_target=$(cd -- "$NESSA_SDK_COVERAGE_TARGET" && pwd -P)
  if [ "$coverage_target" = "$workspace_target" ]; then
    if [ "$created" -eq 1 ]; then
      rmdir -- "$coverage_target" 2>/dev/null || true
    fi
    echo "SDK domain coverage refuses the workspace target directory." >&2
    exit 1
  fi
else
  coverage_target=$(mktemp -d "${TMPDIR:-/tmp}/nessa-sdk-domain-coverage.XXXXXX")
  trap 'rm -rf -- "$coverage_target"' EXIT
fi
echo "SDK domain coverage target: $coverage_target" >&2

: "${RUST_TEST_THREADS:=1}"
export RUST_TEST_THREADS

skip=(--skip link_attack_tests)

CARGO_TARGET_DIR="$coverage_target" cargo llvm-cov -p nessa-agent-domain -p nessa-agent-ports -p nessa-agent-engine -p nessa-session-records -p nessa-session-store -p nessa-mcp-client -p nessa-acp -p nessa-sdk --locked \
  --ignore-filename-regex '/(tests|examples|verification)/|/scripts/rust-test-support/|/nessa-(agent-engine|agent-ports|session-records|session-store|mcp-client|acp|sdk)/|/nessa-local-storage/|/nessa-data/|/nessa-timer/' \
  --fail-under-lines 100 \
  --fail-under-functions 100 \
  --fail-under-regions 100 \
  -- "${skip[@]}"
