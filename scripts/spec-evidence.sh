#!/usr/bin/env bash
set -euo pipefail

: "${SPEC_TEST_REF:?}"
: "${REVISION:?}"
root="$(pwd)"
scratch="$(mktemp -d)"
out="${EVIDENCE_DIR:-$scratch/evidence}"
mkdir -p "$out"
out="$(realpath "$out")"

KANI_VERSION="0.68.0"
KANI_ONLY="${KANI_ONLY:-0}"
SKIP_KANI="${SKIP_KANI:-0}"

echo "HEAD $(git rev-parse HEAD), expected $REVISION"
git status --porcelain --untracked-files=normal
stamp=(--revision "$REVISION")
if [ "$(git rev-parse HEAD)" != "$REVISION" ] || [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "tracked files differ from $REVISION; receipts carry no revision"
  stamp=()
fi

ensure_kani() {
  local found=""
  if command -v cargo-kani >/dev/null 2>&1; then
    found="$(cargo kani --version 2>/dev/null || true)"
  fi
  if [[ "$found" != *"${KANI_VERSION}"* ]]; then
    cargo install --locked --force kani-verifier --version "${KANI_VERSION}"
  fi
  if [ ! -e "${HOME}/.kani/kani-${KANI_VERSION}/toolchain" ]; then
    cargo kani setup
  fi
}

names_a_rule() {
  grep -rqE --include='*.rs' 'fn proof_[a-z][a-z0-9]*_[0-9]+' "crates/$1"
}

prove_crate() {
  local crate="$1" receipt="$out/kani-$1.json"
  if ! names_a_rule "$crate"; then
    (cd "crates/$crate" && cargo kani --output-format terse)
    return
  fi
  spec-test receipt kani --root "crates/$crate" ${proof_revision:+--revision "$proof_revision"} -o "$receipt" || return
  python3 - "$receipt" <<'PYTHON'
import json, sys
unproved = [check for check in json.load(open(sys.argv[1]))["checks"] if check["status"] != "passed"]
for check in unproved:
    print(f"{check['name']}: {check['status']}: {check['details']}")
sys.exit(1 if unproved else 0)
PYTHON
}

prove_crates() {
  export out proof_revision="${stamp[1]:-}"
  export -f names_a_rule prove_crate
  printf '%s\n' "${proved[@]}" | xargs -P "$(getconf _NPROCESSORS_ONLN)" -I '{}' bash -c 'prove_crate "$1"' prove '{}'
}

ensure_spec_test() {
  local stamp_file="${HOME}/.cache/spec-test-ref"
  if command -v spec-test >/dev/null 2>&1 && [ -f "$stamp_file" ] && [ "$(cat "$stamp_file")" = "${SPEC_TEST_REF}" ]; then
    return 0
  fi
  pipx install --force "git+https://github.com/Varuas37/spec-test@${SPEC_TEST_REF}" >/dev/null
  mkdir -p "$(dirname "$stamp_file")"
  printf '%s' "${SPEC_TEST_REF}" > "$stamp_file"
}

ensure_spec_test

if [ -n "${KANI_CRATES+x}" ]; then
  if [ -n "${KANI_CRATES}" ]; then
    read -ra proved <<< "$KANI_CRATES"
  else
    proved=()
  fi
else
  mapfile -t proved < <(grep -rl --include='*.rs' '#\[kani::proof\]' crates | sed -E 's|^crates/([^/]+)/.*|\1|' | sort -u)
fi

if [ "$KANI_ONLY" = "1" ]; then
  if [ "${#proved[@]}" -eq 0 ]; then
    echo "no Kani crates requested"
    exit 0
  fi
  ensure_kani
  prove_crates
  exit 0
fi

: "${PROBES:?}"
probes="$(realpath "$PROBES")"

mapfile -t tested < <(grep -rlE --include='*.rs' 'fn (spec|prop)_[a-z][a-z0-9]*_[0-9]+' crates | sed -E 's|^crates/([^/]+)/.*|\1|' | sort -u)

evidence=()
if [ "${#tested[@]}" -gt 0 ]; then
  packages=()
  for crate in "${tested[@]}"; do packages+=(-p "$crate"); done
  cargo nextest run --profile spec --no-fail-fast "${packages[@]}" -E 'test(/(^|::)(spec|prop)_/)' || true
  spec-test receipt junit target/nextest/spec/junit.xml --runner nextest ${stamp[@]+"${stamp[@]}"} -o "$out/nextest.json"
  evidence+=(--evidence "$out/nextest.json")
fi

if [ -n "${VITEST_JUNIT:-}" ] && [ -f "${VITEST_JUNIT}" ]; then
  vitest_junit="$(realpath "$VITEST_JUNIT")"
  spec-test receipt junit "$vitest_junit" --runner vitest ${stamp[@]+"${stamp[@]}"} -o "$out/vitest.json"
  evidence+=(--evidence "$out/vitest.json")
fi

if [ "$SKIP_KANI" != "1" ] && [ "${#proved[@]}" -gt 0 ]; then
  ensure_kani
  rm -f "$out"/kani-*.json
  prove_crates
fi
for receipt in "$out"/kani-*.json; do
  if [ -f "$receipt" ]; then
    evidence+=(--evidence "$receipt")
  fi
done

spec-test receipt model "$probes" ${stamp[@]+"${stamp[@]}"} -o "$out/model.json"
evidence+=(--evidence "$out/model.json")

tree="$scratch/tree"
git worktree add --detach --quiet "$tree" "$REVISION"
trap 'git -C "$root" worktree remove --force "$tree"' EXIT
cd "$tree"
spec-test verify --require-features --evidence-revision "$REVISION" "${evidence[@]}"
