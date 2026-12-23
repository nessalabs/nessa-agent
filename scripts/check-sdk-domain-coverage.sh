#!/usr/bin/env bash
# Require full source coverage for every nessa-sdk domain context.
# Prerequisites: rustup component add llvm-tools-preview
#               cargo install cargo-llvm-cov --version 0.9.1 --locked
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
root=$(pwd -P)
workspace_target="$root/target"

# Never instrument the workspace `target/` directory. CI names a different
# directory with NESSA_SDK_COVERAGE_TARGET and leaves it in place so the
# coverage job can cache it. A local run gets a temporary directory that is
# removed with this process. The suite stays every SDK test except
# `link_attack_tests`: a domain-test-only filter has not been measured against
# these thresholds, so it is not substituted here.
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

# Coverage instrumentation slows ACP cleanup handshakes enough that parallel
# contract tests can consume each other's short scheduling margin. Run the test
# binaries serially so this domain gate measures code paths deterministically.
: "${RUST_TEST_THREADS:=1}"
export RUST_TEST_THREADS

# Do not run what this does not measure. `link_attack_tests` sweeps every
# Unicode scalar through the ACP adapter's two encoders and reads each result
# back with a CommonMark parser — a few seconds normally, and about twenty
# minutes under instrumentation, for a file this gate excludes from its own
# report. It is the ordinary `cargo test` gate's to run, at full strength; here
# it is pure cost. The domain regions it touches are covered by the domain
# tests, which is asserted by this gate still reporting 100%.
#
# Skipped by module name rather than by listing each test, so a sweep added
# beside them is skipped too. A rename does not weaken anything: the gate goes
# back to being slow, and says so by taking twenty minutes.
skip=(--skip link_attack_tests)

# Never clean or instrument the normal/shared workspace target directory.
# The workspace storage dependency is infrastructure, outside the SDK domain gate;
# keep every SDK domain file included at the same 100% thresholds.
# `nessa-local-database` is the SQLite opener behind ownership snapshots, the
# same kind of dependency as `nessa-local-storage`. `nessa-timer` is the shared
# monotonic deadline implementation, not SDK domain code.
CARGO_TARGET_DIR="$coverage_target" cargo llvm-cov -p nessa-agent-domain -p nessa-agent-ports -p nessa-agent-engine -p nessa-session-records -p nessa-session-store -p nessa-mcp-client -p nessa-acp -p nessa-sdk --locked \
  --ignore-filename-regex '/(tests|examples|verification)/|/scripts/rust-test-support/|/nessa-(agent-engine|agent-ports|session-records|session-store|mcp-client|acp|sdk)/|/nessa-local-storage/|/nessa-local-database/|/nessa-timer/' \
  --fail-under-lines 100 \
  --fail-under-functions 100 \
  --fail-under-regions 100 \
  -- "${skip[@]}"
