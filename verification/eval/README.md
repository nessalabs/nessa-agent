# Evaluation suite

Every e2e-like check of Nessa lives here. The contract (layout, API,
capabilities, receipts) is [docs/design/eval-suite.md](../../docs/design/eval-suite.md);
this page only says how to run it.

```sh
pnpm eval                                  # every story and model run
pnpm eval --only turns                     # an area, a rule ID or a file
pnpm eval --tier pr --seed 7 --shard 1/2   # what one CI leg runs
pnpm eval:test                             # the core's own tests
node verification/eval/src/tiers.ts --tier full   # the CI matrix for a tier
```

Receipts go to `target/eval/junit.xml` and `target/eval/results.json`
(`--out` moves them). A check whose capability is not present is written as
skipped with `not reached: <capability>`.

Stories that need `world.local` start the gateway built by
`cargo build -p nessa-server` (or the binary `MCP_LIVE_NESSA` names).

Node 22.18 or later runs the TypeScript directly; no build step.
