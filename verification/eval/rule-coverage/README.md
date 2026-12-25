# Rule coverage from conversation stress

One page that says which written rules (`design/features/**`) the stress
runs and the rule evidence back, scenario by scenario. CI writes it in the
`rule-coverage` job of `local-auth.yml` into the run summary and keeps it as
the `rule-coverage` artifact. It is advisory: nothing fails on it.

## How a stress step reaches a rule

A stress step checks behaviour, and most of it names no rule. A step reaches
one of a rule's required scenarios only through a tag in
[`stress-tags.json`](stress-tags.json):

```json
"usageSummary": [
  { "rule": "USESUM-003", "scenario": "member-refused", "says": "a member reading usage.getSummary answered" }
]
```

`says` is the start of the failure message that checks that scenario's
observable outcome. Tag a scenario only where such a failure exists in the
step; a step that merely passes through the feature does not count.
`stress-junit.test.mjs` keeps every tag honest: its message is on exactly one
line of the step file, inside a failure push.

## What the page shows

- Every required scenario of every rule, whatever the rule's kind: passing,
  failing, unknown, not reached (a tagged step that did not run), or missing
  (nothing read here names it). A `[model]` rule's scenarios take test or
  property evidence, as spec-test counts them.
- Rules with no required scenarios that only models, proofs or properties
  check, which stress cannot credit.
- Feature files spec-test could not read, and why.
- Stress steps that back no rule.

A failing step fails every scenario it is tagged with, whichever of its
checks failed.

## Running it locally

```sh
pnpm test:e2e:stress -- --out /tmp/stress/shard-1/result.json ...
SPEC_TEST_REF=<sha> REVISION="$(git rev-parse HEAD)" STRESS_RESULTS=/tmp/stress \
  PAGE=/tmp/rule-coverage.md verification/eval/rule-coverage/run.sh
```

`RULE_EVIDENCE` may name a folder of spec-test receipts (the
`rule-evidence` artifact of the state-models job) to read beside stress.
