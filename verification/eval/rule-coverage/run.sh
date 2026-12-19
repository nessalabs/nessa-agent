#!/usr/bin/env bash
set -euo pipefail

: "${SPEC_TEST_REF:?}"
: "${REVISION:?}"
: "${STRESS_RESULTS:?}"
: "${PAGE:?}"
here="$(cd "$(dirname "$0")" && pwd)"
scratch="$(mktemp -d)"
cd "$here/../../.."

node --test "$here"/*.test.mjs

pipx install --force "git+https://github.com/Varuas37/spec-test@${SPEC_TEST_REF}" >/dev/null
python="$(pipx environment --value PIPX_LOCAL_VENVS)/spec-test/bin/python"

runs=()
results=()
while IFS= read -r file; do
  label="$(dirname "${file#"$STRESS_RESULTS"/}")"
  runs+=("$label=$file")
  results+=(--results "$label=$file")
done < <(find "$STRESS_RESULTS" -name result.json | sort)
echo "${#runs[@]} stress runs"

evidence=()
if [ "${#runs[@]}" -gt 0 ]; then
  node "$here/stress-junit.mjs" --out "$scratch/stress.xml" "${runs[@]}"
  if spec-test receipt junit "$scratch/stress.xml" --runner conversation-stress --revision "$REVISION" -o "$scratch/stress.json"; then
    evidence+=(--evidence "$scratch/stress.json")
  fi
fi
if [ -n "${VITEST_JUNIT:-}" ] && [ -f "${VITEST_JUNIT}" ]; then
  if spec-test receipt junit "${VITEST_JUNIT}" --runner vitest --revision "$REVISION" -o "$scratch/vitest.json"; then
    evidence+=(--evidence "$scratch/vitest.json")
  fi
fi
if [ -n "${RULE_EVIDENCE:-}" ] && [ -d "$RULE_EVIDENCE" ]; then
  while IFS= read -r receipt; do
    evidence+=(--evidence "$receipt")
  done < <(find "$RULE_EVIDENCE" -name '*.json' | sort)
fi

"$python" -I "$here/page.py" --tags "$here/stress-tags.json" --revision "$REVISION" \
  "${evidence[@]}" "${results[@]}" --out "$PAGE"
