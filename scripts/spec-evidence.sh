#!/usr/bin/env bash
set -euo pipefail

: "${SPEC_TEST_REF:?}"
: "${REVISION:?}"
: "${PROBES:?}"
out="${EVIDENCE_DIR:-spec-evidence}"
mkdir -p "$out"

pipx install --force "git+https://github.com/Varuas37/spec-test@${SPEC_TEST_REF}" >/dev/null

mapfile -t proved < <(grep -rl --include='*.rs' '#\[kani::proof\]' crates | sed -E 's|^crates/([^/]+)/.*|\1|' | sort -u)
mapfile -t tested < <(grep -rlE --include='*.rs' 'fn (spec|prop)_[a-z][a-z0-9]*_[0-9]+' crates | sed -E 's|^crates/([^/]+)/.*|\1|' | sort -u)

evidence=()
if [ "${#tested[@]}" -gt 0 ]; then
  packages=()
  for crate in "${tested[@]}"; do packages+=(-p "$crate"); done
  cargo nextest run --profile spec --no-fail-fast "${packages[@]}" -E 'test(/(^|::)(spec|prop)_/)' || true
  spec-test receipt junit target/nextest/spec/junit.xml --runner nextest --revision "$REVISION" -o "$out/nextest.json"
  evidence+=(--evidence "$out/nextest.json")
fi

if [ "${#proved[@]}" -gt 0 ]; then
  cargo install --locked kani-verifier --version 0.68.0
  cargo kani setup
fi

for crate in "${proved[@]}"; do
  spec-test receipt kani --root "crates/$crate" --revision "$REVISION" -o "$out/kani-$crate.json"
  evidence+=(--evidence "$out/kani-$crate.json")
done

spec-test receipt model "$PROBES" --revision "$REVISION" -o "$out/model.json"
evidence+=(--evidence "$out/model.json")

spec-test verify --require-features "${evidence[@]}"
