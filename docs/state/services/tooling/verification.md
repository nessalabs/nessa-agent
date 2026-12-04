---
id: tooling-verification
title: Verification commands and model evidence
kind: guide
status: reference
summary: Choose catalog, model, scripted, browser and provider checks by the behavior they exercise.
parent: tooling
sourceRevision: "c23970a0b61590115744f480f95e9981743ac8fa"
sources:
  - package.json
  - scripts/check-changed.mjs
  - scripts/check-frontend-changed.mjs
  - scripts/check-frontend-inputs.mjs
  - scripts/pre-push.mjs
  - scripts/pre-push-reaper.py
  - .githooks/pre-push
  - .github/actions/pnpm-install/action.yml
  - scripts/product-protocol/outputs.mjs
  - scripts/generate-protocol-types.mjs
  - scripts/generate-product-protocol.mjs
  - scripts/check-protocol.mjs
  - scripts/desktop/ci-harness.test.mjs
  - .github/workflows/local-auth.yml
  - scripts/ci-plan.mjs
  - scripts/ci-main-run.mjs
  - scripts/ci-result.mjs
  - scripts/state-docs/check.mjs
  - scripts/state-docs/check.test.mjs
  - scripts/state-docs/coverage.mjs
  - scripts/state-docs/coverage.test.mjs
  - verification/README.md
  - verification/desktop/CHECKLIST.md
  - verification/desktop/scripts/run-all.mjs
  - scripts/workspaces/README.md
  - scripts/subagent-contracts/README.md
diagramLinks: {}
---

# Verification commands and model evidence

Choose a check by what it observes. Catalog validation checks the state pages;
TLC explores an authored finite model; Rust and TypeScript tests exercise code;
browser scripts measure the rendered conversation and workspace. A passing model
does not establish that the program implements it. A source checkpoint records
reviewed code, not a test run.

## State pages and TLC

Follow [state documentation checks](../../../../scripts/state-docs/README.md)
for setup and flags. The default catalog check needs a built Nessa Docs checkout
but no Java. Model checking needs its verified cache, installed only with the
explicit `--install` flag. A normal run does not rewrite pages; `--write` saves
finished findings, including broken and unchecked rules.

The [feature verification map](../../feature-verification.md) accounts for every
feature page across app surfaces, host, gateway, SDK, auth, client, storage and
remote integrations. Each directly modeled owner states its source mapping and
abstraction. Shared-owner links identify the covered portion without claiming
that a backend model proves an entire UI journey. These are safety checks;
they do not prove eventual progress, physical provider termination or a complete
correspondence between the program and its models.

`pnpm docs:state:coverage` fails unmapped stateful features. It distinguishes
indexes, contracts, reference material and explicit external sibling boundaries.
It is a map-completeness check, not a model pass. Run
`pnpm docs:state:coverage && pnpm docs:state:models` for both checks. Linked
models are discovered from the owning pages under `docs/state/tla/`, without
adding a parallel model list to the runner.

## Current repository entry points

These commands are the entry points in `package.json` at this review. The
package manifest owns their implementation; this table is a navigation aid.
`docs:state:*` runs without installing this app's UI dependencies. Other commands
use the repository's normal setup and the prerequisites of their owning guide.

| Command | What it checks |
| --- | --- |
| `pnpm scripts:test` | Developer script tests. |
| `pnpm scripts:cloud:test` | Cloud startup and repair fixtures, separate from the local aggregate. |
| `pnpm frontend:check` | Frontend formatting, lint, contracts, types, tests and build. |
| `pnpm architecture` | Module boundaries and architecture rules. |
| `pnpm agents:check` | Pinned agent runtime tooling. |
| `pnpm protocol:check` | Generated protocol and product contracts. |
| `pnpm auth:test` | Authentication and local storage tests. |
| `pnpm server:test` | Gateway, protocol, client core, device client and vault tests. |
| `pnpm sdk:check` | SDK format, lint, tests and public documentation. |
| `pnpm desktop:check` | Native desktop host checks. |
| `pnpm mcp:check` | Managed MCP server checks. |
| `pnpm database:check` | Local database format, lint and tests. |
| `pnpm images:check` | Image processing format, lint and tests. |
| `pnpm check:changed` | Choose local checks for the changed paths. |
| `pnpm test:e2e:scripted` | Conversation scenarios with a controlled provider. |
| `pnpm test:e2e:stress` | Conversation features under concurrent work and subscription churn. |
| `pnpm test:e2e:chaos` | Conversation interruption and recovery scenarios. |
| `pnpm test:scale` | Gateway load and client scale workload. |
| `pnpm verify:desktop` | Full desktop browser scenario inventory. |
| `pnpm verify:desktop:test` | Browser harness helper tests without browser startup. |
| `pnpm verify:desktop:smoke` | Desktop browser smoke scenarios. |
| `pnpm verify:desktop:perf` | Production browser performance budgets. |
| `pnpm verify:desktop:alpha` | Alpha browser performance scenarios. |
| `pnpm verify:desktop:safe-area` | Window controls and safe-area layout. |
| `pnpm verify:desktop:drag` | Dragging interactions and measurements. |
| `pnpm verify:desktop:focus` | Focus routing and keyboard behavior. |
| `pnpm verify:desktop:responsive` | Responsive browser layouts. |
| `pnpm docs:state:coverage` | Account for direct/shared model owners and expose unmapped stateful features. |
| `pnpm docs:state:check` | State catalog, source links, diagrams and model-file references. |
| `pnpm docs:state:probes` | Pass each original model, then falsify expected rules with finite safety weakenings. |
| `pnpm docs:state:models` | Linked TLC models; optional explicit install and save flags. |
| `pnpm docs:state:test` | Command behavior, synthetic catalogs and opt-in real TLC controls. |

## Local push checks

The pre-push hook compares the checkout with the commits being pushed before
running any checks. It refuses dirty checkouts and non-HEAD commits. Use
`pnpm check:changed --plan --push --git` to see the checks it will select.
`pnpm check:changed` without `--push` still selects the larger package checks
for a local review.

A frontend source change checks formatting and lint on the changed files,
then runs the related Vitest tests and the owning TypeScript check. Tests that
open files directly, such as the desktop stylesheet tests and the shared
thread-report fixture test, are also selected by their inputs. Browser harness
changes run their helper tests. Git-discovered paths keep their original
spelling; only manually supplied paths get separator normalization.

The hook chooses its baseline separately from the checks that own specific
inputs. The manifest defines what each check runs. The planner selects the
owners even when another file widens the baseline.

| Changed inputs | Local plan |
| --- | --- |
| Only known inputs | Run the owning checks and the narrow baseline. |
| Any unknown input | Run the owning checks before the full `pnpm check` baseline. |
| An input with multiple owners | Select each direct check once in the declared order. The full baseline may run some of those suites again. |
| Only registered hook wrappers change in the manifest | Run the changed wrappers and the hook harness with the narrow baseline. |
| A registered wrapper changes as part of a broader manifest edit | Run the changed wrapper before the full baseline; a missing or failing wrapper stops the push. |
| Git cannot discover the change list | Run the full baseline instead of treating the push as documentation-only. |

The hook harness owns the workflow assertions. UI preparation inputs run the
real UI tooling tests; the cloud fixture's stub does not stand in for them.
Desktop helper tests own frontend source and desktop fixtures, the shared
client package, SDK model data, and the shared harness, schemas, defaults, and
configuration they use. The frontend source boundary includes features such as
onboarding, which the seeded workspace can load through shared models. A model
catalog or client runtime change still selects the helper tests when a lockfile
change widens the plan.
The protocol generators publish their output paths in one inventory. A change
to one of those paths selects `protocol:check` directly, for Rust and TypeScript
alike, before `pnpm check` in a full plan. This includes `generated_types.rs`,
the two product Rust `generated.rs` files, and `catalog.ts`. Changes to the
generator tooling also run the drift check without replacing the full
baseline. Webhook package changes run the webhook suite directly even in a
full plan. A script named `test` is not evidence that it still calls another
package's tests.
The local plan does not replace the required hosted gate.

Cloud startup fixtures use Bash, Python and tar against an isolated tool
fixture. The local hook runs them for cloud startup and its preparation inputs,
even when other paths in the same push need the full local check.
The required Linux frontend job runs them separately from `pnpm frontend:check`;
neither that command nor `pnpm check` runs them indirectly. To check cloud setup
locally without the rest of the repository suites, run `pnpm scripts:cloud:test`.

A cloud sandbox runs the hook as root, under a PID 1 that does not reap
orphaned processes. CI runs as an ordinary user under an init that does. Root
ignores file permission bits, so a test that makes a directory read-only and
expects a refused write would pass in CI and fail in the sandbox. As root on
Linux, `.githooks/pre-push` therefore runs the checks under `setpriv` without
`dac_override`, `dac_read_search` and `fowner`, inside
`scripts/pre-push-reaper.py`, a child subreaper that reaps what a test orphans.
The checks then see what CI sees, and no test is skipped. Elsewhere the hook
runs `scripts/pre-push.mjs` directly.

In CI, `.github/actions/pnpm-install` fetches the pinned pnpm with
`corepack install` before anything reads pnpm, and tries four times: a cut
registry download is a network fault, not a failed install, and a lazy fetch
inside a command substitution hid it until the cache step reported a missing
path.

## Merge queue

A pull request's checks run on its branch merged with `main` as it was when
the run started. Two pull requests can each pass that way and still break
`main` together: one adds a rule every product method must follow, the other
adds a method that does not follow it. Every branch then inherits the break,
and its pre-push hook refuses until someone patches `main`.

`main` therefore takes changes through a GitHub merge queue. The queue builds
each entry on top of the newest `main` (and the entries ahead of it) and runs
`local-auth.yml` on that exact commit as a `merge_group` event. Only a commit
that passed lands.

The queue run checks what combining can break, not what the pull request
already proved. `scripts/ci-plan.mjs` gives a `merge_group` event its own plan:
every crate is linted (`cargo clippy` with `-D warnings` in the
`gateway-contract` job), the frontend job runs `pnpm frontend:check` (format,
lint, protocol and generated-file checks, type checks, unit tests, build), and
the state models and workflow lint run as always. The long behaviour suites
(conversation stress, scripted and chaos, the native desktop job, the platform
`local-auth` legs, Windows and SDK coverage) say `full=false` and are skipped
there. They ran on the pull request and run again on the push to `main`.
`scripts/ci-result.mjs` accepts those skips only when the plan output says
`false`, and its tests try every combination of skipped jobs for a queue
entry.

Each push to `main` has a concurrency group of its own, named by its commit,
so it starts as soon as a runner is free. Runs for one branch or queue entry
share a group, and a newer pull request run cancels the older one. A shared
`main` group was tried and left every new `main` run pending with no visible
run holding the group (runs 47003092373 to 47008945630), so `main` never
started. Instead, the `changes` job of a `main` run asks
`scripts/ci-main-run.mjs` whether to do the work. The run of `main`'s tip
always does. A run whose commit `main` has moved past plans nothing
(`superseded`) only while another `main` run started full work in the last
hour: every compile and browser job is skipped, `Required checks passed`
accepts that like a documentation-only change, and the runners go to that
newer run, which checks the older commit's change too. Without the hour, a
day of merges faster than the runner queue left every `main` run finding a
newer commit by the time it started, so none ran the stress check for eight
hours (2026-12-04). `scripts/ci-main-run.test.mjs` walks every schedule of up
to four pushes and start delays: the tip always runs, every run starts with a
full run in the hour before it, and every commit is covered by a full run of
it or a newer one. The same walk with no hour finds the starvation. `tag-release.yml` starts a release only from a
run whose `gateway-contract` job ran and passed, so a skipped run never claims
a release. The workflow token may not create tags, so the release is a draft
that targets that commit, and publishing it makes the tag. This release paragraph
was reconciled with `.github/workflows/tag-release.yml` and
`.github/workflows/release.yml` after this page's checkpoint. The rest of the
page was not reviewed again, so the checkpoint stays where it was. Main merges without the queue while threads
merge on a clean review, so this is what keeps a busy day from stacking dozens
of full `main` runs ahead of every pull request.

To merge, a thread enables auto-merge (squash) on its ready pull request
instead of merging it directly. The queue picks it up once its own checks and
review are clean. The required check is `Required checks passed`.

## What to run next

The [browser verification guide](../../../../verification/README.md) owns CLI
options, dev versus production preview ownership and JSON/exit-status semantics.
The [desktop checklist](../../../../verification/desktop/CHECKLIST.md) owns the
scenario inventory and budgets, including checks discovered by the full runner
that have no dedicated package alias. Run the relevant scenario while iterating
and the required suite before handing off a UI change.

The scripted conversation runner uses a controlled provider; stress exercises
conversation features and subscription churn; chaos explores interrupted
operations. Their fixtures do not establish real-provider behavior. Parent Stop
has its own `verification/desktop/scripts/parent-stop.mjs` check and stress step;
it is separate from SDK attachment close. Inspect each script's options through
its owning guide before a long run.

[Provider contract capture](../../../../scripts/subagent-contracts/README.md)
is opt-in and records provider/runtime provenance. The
[Boat workspace check](../../../../scripts/workspaces/README.md) uses a real
account and disposable billable VMs; it is excluded from default CI. Neither
runs as part of state catalog or model checks. The scale harness also has its
own workload and evidence; model state counts are not throughput measurements.

## Native device and integration checks

The [native-device guide](../../../../verification/native-device/README.md)
owns the focused Swift queue and product-request probes introduced on main.
They compile production wrapper/lane code with narrow test stand-ins. Their
result is separate from a phone app, generated native package, TLS listener or
real provider. The [native submission owner](../client/native-submissions.md)
records the actual queue and downstream ticket boundaries. The Swift FIFO is
unbounded; finite TLA request counts are analysis bounds, not runtime admission
limits or queue-wait deadlines.

The updated [browser verification guide](../../../../verification/README.md)
also records context-admission stress steps from integrated main. Listing them
here does not claim that the whole stress suite ran locally in this pass.

## Review scope

This page inventories the manifest and the cited verification guides. The
[latest recorded qualification](../../provenance.md#integrated-main-qualification-2026-11-02)
records actual local checks and exclusions. Listing an entry point here does not
claim its suite passed.

The current source review covers local push selection, including mixed fallback
plans, changed script wrappers, filesystem test inputs, desktop helper inputs,
and the protocol output inventory. Hosted ownership of the frontend and cloud
test suites is unchanged. Check selection is a tooling contract, not a product
lifecycle; this review does not requalify browser evidence or product models.

The review at the recorded checkpoint compared every listed source since the
previous one. It covers the root pre-push wrapper, the pinned pnpm install
retry, the merge queue plan and its skip rules, the per-commit `main` group
and its superseded plan, the `state-models` job, the product answer-shapes output and the
source-comment lint. The added browser and stress steps in `local-auth.yml`,
`run-all.mjs` and the desktop checklist are inventory changes owned by their
guides; this page does not restate them.


## Reader-quality correction (2026-11-03)

A docs-only reader exercise and source-aware review corrected two owner pages:
backup acceptance and native submissions. The
[review record](../../../../verification/state-models/reader-review.md) records
the tasks and findings resolved. Catalog validation accepted all 173 pages, and
Chrome rendered all 209 diagrams without errors after the edits. This sampled
prose review did not rerun TLC or product tests and does not refresh unrelated
source checkpoints.
