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
  - scripts/push-plan.mjs
  - scripts/check-pushed-files.mjs
  - scripts/check-rust-changed.mjs
  - scripts/check-scripts-changed.mjs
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
  - scripts/ci-sweep-queue.mjs
  - .github/workflows/sweep-queue.yml
  - scripts/ci-result.mjs
  - scripts/state-docs/check.mjs
  - scripts/state-docs/check.test.mjs
  - scripts/state-docs/coverage.mjs
  - scripts/state-docs/coverage.test.mjs
  - verification/README.md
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
running any checks. It refuses dirty checkouts and non-HEAD commits. Then it
runs the quick checks `scripts/push-plan.mjs` selects for the branch's paths;
`node scripts/push-plan.mjs` prints that plan.

The hook is a pre-flight, not a second CI. Required CI runs every suite on
every pull request, so the hook never runs one: no `cargo test`, no full
Vitest run, no build, and no fallback to `pnpm check`. A path no row owns adds
no check. What it keeps is what fails in seconds and used to break `main`:

| Changed inputs | Push check |
| --- | --- |
| Anything | `push:files`: a file `.gitignore` excludes, a leftover conflict marker, or a prose comment the branch adds to source. |
| Formatter or lint configuration | `format:check` or `lint` over the repository. |
| Frontend, package, verification or script sources | `frontend:changed`: Prettier and ESLint on the changed files, the Vitest files that import them, and tests selected by their inputs. |
| A script or a node test | `scripts:changed`: the changed test, and the test beside each changed script. |
| Rust, TypeScript or package sources | `architecture:check`. |
| Protocol sources, generators or generated outputs | `protocol:check`. |
| TypeScript sources or their configuration | `typecheck`, and `client:typecheck` for the client package. |
| A workspace crate or the desktop host | `rust:changed`: `rustfmt` and clippy on the changed crates only. The host is linted only where WebKitGTK is installed. |

`push:files` asks git which branch paths `.gitignore` excludes, so
`.gitignore` stays the one list of what is never committed. `rust:changed`
lints only the crates the branch changes, not their dependents, and asks
`scripts/desktop/host-build.mjs` whether this machine can build the desktop
host: on Linux that is whether pkg-config finds WebKitGTK, so CI, which
installs it, never skips. `scripts:changed` runs `name.test.mjs` beside a
changed `name.mjs`; suites that reach a script from further away are CI's.

`pnpm check:changed` is the separate, larger local review: it selects the
package suites that own the paths, or the full `pnpm check`.
The local plan does not replace the required hosted gate.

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

The one check a merge waits for is `Required checks passed`. It names every
job that can find a break in what we ship: workflow lint, `gateway-contract`,
`frontend`, the Linux and macOS tests, SDK coverage, one live gateway and
window (`live-world`), the evaluation tier (`evals`, in eight parts),
`conversation-checks`, the native Linux window, the state models and Kani
proofs, and `windows-compile`, which only compiles every crate and test on
Windows. `Every check passed` adds the jobs a merge does not wait for: the
Windows tests, which run once a night (`windows` in `scripts/ci-plan.mjs`) to
show what is broken there, because no release is built for Windows, and
`model-controls`, which breaks each model on purpose to test its check.

Work that another build already does is not repeated on every change:

| Work | Who does it | When `local-auth.yml` does it too |
| --- | --- | --- |
| The optimized desktop runtime | `release.yml` builds and verifies it for every release | The change touches packaging (`packaging` in `scripts/ci-plan.mjs`), or the run is scheduled. The native window otherwise runs on a debug build of the same files (`NESSA_RUNTIME_PROFILE=dev`), so the window meets the optimized one on the schedule, not on each released commit |
| Negative controls and advisory rule evidence | the six-hourly run | A state page or the model scripts changed |

The queue run checks what combining can break, not what the pull request
already proved. `scripts/ci-plan.mjs` gives a `merge_group` event its own plan:
every crate is linted (`cargo clippy` with `-D warnings` in the
`gateway-contract` job), the frontend job runs what `pnpm frontend:check`
runs, as separate steps (format, lint, protocol and generated-file checks, type
checks, unit tests, build), and workflow lint runs as always. `state-models`
checks what the entry changed since the queue's base. `linux-tests` runs every
crate's tests, `live-world` starts the product, and `macos-tests` lints every
crate and runs its smoke and platform checks. The shared Rust suite on macOS,
`macos-rust-tests`, is skipped (`platform_tests=false`). `windows-compile` runs, and the
nightly Windows tests do not. The long behaviour suites (the evaluation
tier, scripted and chaos, the native desktop job and SDK coverage) say `false`
and are skipped there too.
They ran on the pull request and run again on the push to `main`. The
conversation stress check runs on neither (below). `scripts/ci-result.mjs` accepts those skips only when the plan output
says `false`, and its tests try every combination of skipped jobs for a queue
entry.

### Stress shards

The conversation stress check does not run per change: only a scheduled run
of `local-auth.yml` on `main` (every six hours) and a run started by hand
(`workflow_dispatch`) plan it (`STRESS_EVENTS` in `scripts/ci-plan.mjs`).
Pull requests, merge queue entries and pushes to `main` skip it with
`stress=false`. It held a runner for up to two hours on every push, while
merges landed faster than the runners could start them. A change that adds
a stress step still adds it in the same pull request, and its author runs
that step with `--only <kind>` before asking for review; a failing scheduled
run is triaged like a red `main`.

It runs its plan split over `STRESS_SHARDS`
runners (`scripts/ci-plan.mjs`), each with `--shard i/n`
(`verification/desktop/scripts/lib/stress-plan.mjs`). The plan is made whole
and then divided, so the n shards together run every planned step exactly
once, each in the plan's order. Shard 1 holds every step the plan assigns
or tracks an access mode for (switches, raises, permission answers, the steps the
plan switches to Ask for, and the reply turns that fill up `rounds`), so the
modes the plan wrote still hold. Every other shard starts in Ask, and before
a step whose mode in the whole plan differs from its own it inserts a plain
switch (marked `setup`) to that mode, so each step runs at the access mode
it would have had in the unsplit plan. Every other kind of
step goes to one shard by a hash of its name, so adding a step never moves an
existing one. A step that follows another (`after`, such as the reply after a
failed turn) stays in its shard. Shard 1 also runs the job's one-off checks
(host service, remote host, the Codex and OpenCode scenarios, the sandbox
steps as root).

Each shard still stops at its own first failure, since a step that failed can
leave the main conversation in a state that makes every later step wait out
its deadline. Before the split, one failure reported the 8 to 117 steps
after it as not run; now it hides only the rest of its own shard, and the
other shards report their own results. `stress-plan.test.mjs` checks that the
shards cover the plan once and in order, that every step of every shard runs
at the mode the whole plan has in force there, that a following step stays
with its step, and that the stress step's
timeout covers the largest shard and the whole plan run as one shard (the
workflow's fallback when the plan output is missing).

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

A `superseded` run still waits for a runner before it can plan nothing, and the
other `main` push workflows (sandbox runner, store contract, pinned agents,
evaluation) have no superseded plan at all, so a day of merges still stacks a
queue of runs nobody needs. Every 15 minutes `sweep-queue.yml` runs
`scripts/ci-sweep-queue.mjs`, which cancels each `main` push run that has not
started while a newer `main` push run of the same workflow is also waiting. A
run has started once any of its jobs has: GitHub calls a run `queued` again
while its next jobs wait for a runner. The sweep
never touches a started `main` run, a scheduled run or a merge queue run, and
the newest waiting run of each workflow always stays, so the commit it
checks covers the cancelled ones. `scripts/ci-sweep-queue.test.mjs` walks the
same push and start schedules as `ci-main-run.test.mjs` with the sweep added at
both offsets of its 15-minute clock, and checks the same three properties; the
same walk that also cancels the newest waiting run loses the newest commit. The
sweeper itself needs a runner, so in a full queue it waits its turn too.

The same script also runs when a pull request closes. It cancels every waiting
or started pull request run whose branch has no open pull request, because
`main`'s own run checks what was merged. Just before each cancel it asks again,
so a pull request opened meanwhile keeps its runs. A closed fork's runs wait for
the next 15-minute sweep, because its own event has no permission to cancel.

These two paragraphs and the two sources were added after this page's checkpoint, which
stays where it was.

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

The [native-device guide](../../../../crates/nessa-device-client/tests/swift/README.md)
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
