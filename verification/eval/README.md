# Evaluation suite

Every e2e-like check of Nessa lives here. The contract (layout, API,
capabilities, receipts) is [docs/design/eval-suite.md](../../docs/design/eval-suite.md);
this page only says how to run it.

```sh
pnpm eval:prepare                          # builds what the checks need, again after a change
pnpm eval                                  # every story and model run
pnpm eval --only turns                     # an area, a rule ID or a file
pnpm eval --tier pr --seed 7 --shard 1/2   # what one CI leg runs
pnpm eval --tier pr --changed-from origin/main  # only the areas a diff reaches
pnpm eval --tier full --engine webkit      # window checks of one engine, and the rest
pnpm eval:test                             # the core's own tests
node verification/eval/src/tiers.ts --tier full   # the CI matrix for a tier
```

Receipts go to `target/eval/junit.xml` and `target/eval/results.json`
(`--out` moves them). A check whose capability is not present is written as
skipped with `not reached: <capability>`, and a check of an area that
`--changed-from` does not reach (its `reach.json`) as `not reached: area not
changed`. With `--tier`, an area that has used its `ci.json` budget starts no
more checks; the rest fail as over budget.

`pnpm eval:prepare` installs the pinned Claude and Codex programs and builds the
gateway, the gateway with stand-ins (agent catalog, model choices, key store,
login shell, clock) and the window. Without it those checks are not reached.
Terminal panes also need the terminal helper, which CI builds with Ghostty
(`.github/actions/eval-world`).
The real Claude program talks to a scripted model on this computer
(`turns/real-claude.ts`), so no check spends a plan. Window checks also need their browser:
`pnpm exec playwright install chromium webkit`.

Stories that need `world.local` start the gateway built by
`cargo build -p nessa-server` (or the binary `MCP_LIVE_NESSA` names).

Node 22.18 or later runs the TypeScript directly; no build step.
