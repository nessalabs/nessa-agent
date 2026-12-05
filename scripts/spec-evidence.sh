#!/usr/bin/env bash
set -euo pipefail

: "${SPEC_TEST_REF:?}"
: "${REVISION:?}"
: "${PROBES:?}"
root="$(pwd)"
scratch="$(mktemp -d)"
out="${EVIDENCE_DIR:-$scratch/evidence}"
mkdir -p "$out"
out="$(realpath "$out")"
probes="$(realpath "$PROBES")"

echo "HEAD $(git rev-parse HEAD), expected $REVISION"
git status --porcelain --untracked-files=normal
stamp=(--revision "$REVISION")
if [ "$(git rev-parse HEAD)" != "$REVISION" ] || [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "tracked files differ from $REVISION; receipts carry no revision"
  stamp=()
fi

pipx install --force "git+https://github.com/Varuas37/spec-test@${SPEC_TEST_REF}" >/dev/null

mapfile -t proved < <(grep -rl --include='*.rs' '#\[kani::proof\]' crates | sed -E 's|^crates/([^/]+)/.*|\1|' | sort -u)
mapfile -t tested < <(grep -rlE --include='*.rs' 'fn (spec|prop)_[a-z][a-z0-9]*_[0-9]+' crates | sed -E 's|^crates/([^/]+)/.*|\1|' | sort -u)

evidence=()
if [ "${#tested[@]}" -gt 0 ]; then
  packages=()
  for crate in "${tested[@]}"; do packages+=(-p "$crate"); done
  cargo nextest run --profile spec --no-fail-fast "${packages[@]}" -E 'test(/(^|::)(spec|prop)_/)' || true
  spec-test receipt junit target/nextest/spec/junit.xml --runner nextest "${stamp[@]}" -o "$out/nextest.json"
  evidence+=(--evidence "$out/nextest.json")
fi

if [ "${#proved[@]}" -gt 0 ]; then
  cargo install --locked kani-verifier --version 0.68.0
  cargo kani setup
fi

for crate in "${proved[@]}"; do
  spec-test receipt kani --root "crates/$crate" "${stamp[@]}" -o "$out/kani-$crate.json"
  evidence+=(--evidence "$out/kani-$crate.json")
done

spec-test receipt model "$probes" "${stamp[@]}" -o "$out/model.json"
evidence+=(--evidence "$out/model.json")

tree="$scratch/tree"
git worktree add --detach --quiet "$tree" "$REVISION"
trap 'git -C "$root" worktree remove --force "$tree"' EXIT
cd "$tree"
spec-test verify --require-features --evidence-revision "$REVISION" "${evidence[@]}"
