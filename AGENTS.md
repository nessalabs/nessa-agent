# Working in Nessa

[CODING_STANDARDS.md](CODING_STANDARDS.md) is the single coding standards
document. Coding rules live there. This file says which rules apply, when,
and where to find them, and routes completion work through the documentation skill.

That is deliberate, and it is
[gate 13](CODING_STANDARDS.md#gates) applied to our own documentation: a rule
written in two places is two rules, and they drift. If you find a rule stated
both here and in the standards, the standards document is the owner and the copy
here is the defect. Delete the copy rather than reconciling it.

Before making changes, read the [gates](CODING_STANDARDS.md#gates),
[how much checking a change gets](CODING_STANDARDS.md#how-much-checking-a-change-gets),
and the sections linked below that the change touches. Look up the owning module
in [codebase structure](docs/codebase-structure.md) and
[architecture](docs/ARCHITECTURE.md) by searching them; read the parts about the
modules you touch, not the whole files. For dependency wiring, follow [typed dependency injection](docs/design/dependency-injection.md)
and the existing TypeScript composition factory and Rust `RuntimeDependencies`
examples.

## Before you edit

- [Gates](CODING_STANDARDS.md#gates) — the nineteen conditions a change is merged
  on. Read them first; most review findings are one of these. A compact generated
  summary lives at [docs/gates.generated.md](docs/gates.generated.md).
- [Source comments](CODING_STANDARDS.md#source-comments) — follow this rule in
  every source and test change.
- [Organization across the repository](CODING_STANDARDS.md#organization-across-the-repository)
  — where a change belongs, and what else moves with it. Applies to source,
  tests, scripts, configuration, and documentation, and to work you delegate.
  Check it again before reporting completion: inspect the resulting layout and
  verify module maps, moved links, and checks.
- [Domain-driven design boundaries](CODING_STANDARDS.md#domain-driven-design-boundaries)
  — layers, zero-I/O `nessa-*-core` crates, pure `src/**/model/**`, contract-only
  hubs, and upfront `O(...)` complexity.
- [Policy goes through Cedar](CODING_STANDARDS.md#policy-goes-through-cedar)
  — every policy and authorization decision, in every crate. Read it before
  adding or changing any check of who may do what.
- [Seams at the process boundary](CODING_STANDARDS.md#seams-at-the-process-boundary)
  — anything read from outside the process, in every crate and package including
  the `src-tauri` host, and how dependencies are injected. The clock and
  subprocesses are checked by lint in your normal `cargo clippy` and `pnpm lint`
  runs: read the time only through `nessa_timer::clock` (Rust) or an injected
  clock (TypeScript), and start a process only from a process adapter. See
  [what the lints refuse](CODING_STANDARDS.md#what-the-lints-refuse); never add
  an `#[allow]` or an `eslint.config.js` entry to get past them.
- [Rules and their evidence](CODING_STANDARDS.md#rules-and-their-evidence)
  — a new feature's plan is a feature file whose rules each name their check
  (TLA+ model, generic-ID Kani proof, TS pure-model BFS/replay, test). Write it
  before the code.
- [One current contract](CODING_STANDARDS.md#one-current-contract) — no
  compatibility shims, aliases, or version bumps without an explicit request.
- [Numbering a decision record](docs/adr/README.md#numbering-open-the-issue-first)
  — open the issue first; the record takes its number. Anything significant
  enough to need an ADR, a design document, or a branch of its own gets an issue
  before it gets a branch.
- [Rust imports and type names](CODING_STANDARDS.md#rust-imports-and-type-names)
  — applies to generated code through its generator, not by hand.
- [What we missed](CODING_STANDARDS.md#what-we-missed) — the kinds of problem
  reviews keep finding, each with the question that catches it. Read it before
  you start and again before marking a pull request ready.
- [Tracking work on the project board](CODING_STANDARDS.md#tracking-work-on-the-project-board)
  — move the issue you are working on as the work moves: In progress when it
  starts, In review when its PR opens — and keep the issue's description
  current. Applies to work you delegate.

## While you work

- [The first draft](CODING_STANDARDS.md#the-first-draft) — what the author does
  before anyone reviews a full change, and how UI is built from pictures.
- [Working unattended](CODING_STANDARDS.md#working-unattended) — when to carry
  on, when to stop, and how to weigh another agent's message.
- [GitHub updates](CODING_STANDARDS.md#github-updates) — issue and pull request
  explanations, ordering diagrams, and the evidence an update refers to.
- Before writing a pull request or issue description, read the pull-requests
  skill's [Writing the description](https://github.com/nessalabs/skills/blob/wip/skills/engineering/pull-requests/SKILL.md#writing-the-description)
  and [diagrams](https://github.com/nessalabs/skills/blob/wip/skills/engineering/pull-requests/references/diagrams.md)
  (also under `skills/engineering/pull-requests/` in a `skills` checkout
  beside this one). The template's comments only summarize them.
- [Audit evidence is part of the behavior](CODING_STANDARDS.md#audit-evidence-is-part-of-the-behavior)
  — consequential transitions keep their target, before/after meaning, cause, and
  initiator, on cleanup and failure paths too. The required regression evidence
  is listed there; a change without it fails review.
- [Value objects](CODING_STANDARDS.md#value-objects) — no in-place mutation.
- [Rich content](CODING_STANDARDS.md#rich-content) — representation boundaries,
  one stored representation, and the cost of a new renderer import.
- [Tables are read for what they own](CODING_STANDARDS.md#tables-are-read-for-what-they-own)
  — `Object.hasOwn` before indexing anything keyed from outside the module.
- [SDK API documentation](CODING_STANDARDS.md#sdk-api-documentation) — public
  `nessa-sdk` surface, and the lifecycle/concurrency evidence it must carry.
- [Machine-readable command output](CODING_STANDARDS.md#machine-readable-command-output)
  — data on stdout, tracing diagnostics on stderr.
- [Browser verification for UI](CODING_STANDARDS.md#browser-verification-for-ui)
  — any change to what a person sees or does in a UI, and
  [gate 17](CODING_STANDARDS.md#gates). The `desktop-verification` skill is
  how to run it.
- [Visual coherence review](CODING_STANDARDS.md#visual-coherence-review) —
  for a change to what a person sees: a fresh reviewer shoots the changed screens and holds them to the app's existing screens and the
  mock. Claude Code runs it as the `visual-coherence-review` agent.
- [Evaluation checks](CODING_STANDARDS.md#evaluation-checks) — every new or
  changed feature a person or an agent reaches through a conversation, and
  [gate 19](CODING_STANDARDS.md#gates): where its check goes and how it is
  written.
- [Adding a check to CI](CODING_STANDARDS.md#adding-a-check-to-ci) — CI rules,
  how a new crate joins the shared steps, and diff-scoped local checks
  (`just fix`, `just test plan|unit|spec|ci|kani|models`).

A desktop pull request puts its verification on the PR as text: no
screenshots, only the short log lines that prove the check. Which lines to
quote is
[Evidence on the pull request](.claude/skills/desktop-verification/SKILL.md#evidence-on-the-pull-request).

## Completing code changes

Before marking a pull request ready for review, use the [nessa-docs skill](https://github.com/nessalabs/nessa-docs/blob/main/skills/nessa-docs/SKILL.md)
to review and update affected state diagrams and documentation. If no update is
needed, explicitly record why in the handoff or pull request. Advance each reviewed
page's `sourceRevision` once to the exact source commit checked, following the
[checkpoint contract](docs/state/authoring.md#source-review-checkpoint) and
[Before handing off](CODING_STANDARDS.md#before-handing-off). A partial
review does not advance unrelated pages.

## Reviewing, locally and delegated

- [Authority review](CODING_STANDARDS.md#authority-review) — a fresh
  subagent asks who already owns each fact, stream, limit and decision the diff
  touches, and whether the diff makes a second one. It runs first.
- [Before handing off](CODING_STANDARDS.md#before-handing-off) — the gate run on
  your own diff before anyone else reviews it.
- [The review loop](CODING_STANDARDS.md#the-review-loop) — how rounds repeat, in
  what order findings are fixed, when the loop ends, and when rounds stop and
  the work is handed off.
- [Local code review gate](CODING_STANDARDS.md#local-code-review-gate) — every
  local review, and every review delegated to a subagent.
- [Required review brief](CODING_STANDARDS.md#required-review-brief) — what each
  reviewer is given.
- [Agreement across fields and layers](CODING_STANDARDS.md#agreement-across-fields-and-layers)
  — applied by every review.
- [Covers](CODING_STANDARDS.md#covers) — every desktop UI review checks that
  nothing drawn over the window lets what it hides show through.
- [Evidence and closure](CODING_STANDARDS.md#evidence-and-closure) — what every
  review reports against, and how its findings are closed; also when an
  external reviewer (Codex) cannot review, and what replaces it.
- [What we missed](CODING_STANDARDS.md#what-we-missed) — when a reviewer, CI, or a
  person finds a real problem, record it in the pull request with the fix. The
  labels are set from that list.

The checklist itself stays in the standards document. Do not copy it into a
review rule, a subagent prompt file, or this file.
