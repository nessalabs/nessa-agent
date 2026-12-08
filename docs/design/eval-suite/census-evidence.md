# Eval suite census: evidence paths

Read at nessa-agent ea562d80 and spec-test 11353a6, the pin `local-auth.yml` held on 2026-12-07; line numbers below are at that revision. The pin is now 58adaf9 (spec-test 0.6.0, E4s), whose changes are noted where they apply. Part of the [evaluation suite](../eval-suite.md) contract.

## How a result becomes a receipt today

| Source | Producer | Receipt | Where |
|---|---|---|---|
| Rust `spec_<prefix>_<n>_<scenario>` and `prop_` tests | `cargo nextest run --profile spec` | `spec-test receipt junit --runner nextest` | `scripts/spec-evidence.sh:28-33` |
| Kani `proof_` harnesses | `cargo kani` per crate | `spec-test receipt kani` | `scripts/spec-evidence.sh:35-44` |
| TLA+ models and probes | `scripts/state-docs/probe-models.mjs` | `spec-test receipt model` | `scripts/spec-evidence.sh:46-47` |
| Vitest `[ID|test|scenario]` names | none: no JUnit reporter runs in CI | none | `vitest.config.ts` |
| Stress steps, chaos, desktop checks | `result.json` and failure strings | none | `conversation-stress.mjs`, `conversation-chaos.mjs` |
| spec-test verify | `spec-test verify --require-features --evidence-revision` on a clean worktree | | `scripts/spec-evidence.sh:49-53`, run by the `state-models` job (`local-auth.yml`, step "spec-evidence") when `scripts/spec-scope.mjs` says a rule or crate with rule checks changed |

## What spec-test accepts

- One tag per case, `[ID|test|property|scenario?]`, ID `[A-Z][A-Z0-9]*-\d+`, scenario kebab case; more than one tag is an error (spec-test `src/spec_test/junit.py:9-27`).
- Results for rules no feature file declares are dropped (`verifier.py:60-75`).
- Imported evidence counts only when it carries the current clean revision; otherwise a required scenario reads "no evidence for the current clean revision" (`verifier.py:91-101`). So nightly-only evidence is UNKNOWN on a pull request. spec-test 0.6.0 (E4s) adds `verify --ancestor-evidence-hours HOURS`, which also counts scenario evidence pinned to an ancestor committed at most HOURS before the verified commit; the evidence step does not pass it yet.
- From 0.6.0 a rule may name model rules and required scenarios together; it passes only when both parts pass, `model-proof` evidence counts only toward the model rules, and a `[model]` rule's scenarios take `test` or `property` evidence.
- Statuses rank passed < unknown < skipped < failed (`junit.py:30`). The eval suite writes not reached and pass-on-retry as `skipped` with a reason.

## What the PR tier can select on

- `scripts/ci-plan.mjs` decides which crates a diff reaches.
- `scripts/spec-scope.mjs` decides whether the evidence step runs.
- Each eval area's `reach.json` adds its own crates and paths; no shared map.

## Corrections to the plan

- The verifier lines are `verifier.py:60-75` (undeclared rules dropped) and `verifier.py:91-101` (revision), not `:64-71` and `:89-92`.
- Vitest tags exist in about 5 test files but nothing collects them into a receipt; the eval JUnit is the first TypeScript evidence path.
