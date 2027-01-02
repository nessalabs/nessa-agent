# Self-evolving permission and spin-detection decision cores

## User intent

People should not have to repeat the same narrow permission approval after waiting
half a minute across five consecutive unreversed asks, keep an automatic rule
active when they keep stopping or undoing its actions within a minute, or watch an
agent burn through context repeating the same failing tool call or oscillating
`A -> B -> A -> B` file edits while tests stay red. At the same time, a suggested
allow rule must never bypass a prior human denial or reversal, and user or policy
permission denials or passing command runs must never be misclassified as agent
spin.

Tracking issue: `#3531`.

## Scope fence

- **In this change:** Pure zero-dependency decision cores in
  `crates/nessa-guard-core` (`PermissionEvolutionCore` for Phase 4A permission
  rule proposals and `SpinDetectorCore` for Phase 4D cross-provider spin/thrash
  detection), inductive Kani proofs (`EGUARD-001`, `EGUARD-002`), and deterministic
  scenario tests (`EGUARD-003`, `EGUARD-004`).
- **Deferred follow-ups:** Gateway persistence, Cedar policy proposal storage and
  confirmation RPCs, and desktop prompt/pause cards once the trace and scorecard
  gateway slices land. Authorization itself remains strictly in Cedar (Gate 18);
  `PermissionEvolutionCore` only proposes candidate rule changes for human review.

## Single-authority table

| Fact or decision | Single owner | Other layers |
| --- | --- | --- |
| Per-scope human allow/deny streak, cumulative human wait, post-allow 60s reversal count, and `PermissionEvolutionProposal` emission | `ScopePermissionState` and `PermissionEvolutionCore` (`crates/nessa-guard-core/src/permission_evolution.rs`) | None in `crates/` or `src/` (gateway shell will project proposals read-only) |
| Per-turn identical executed fault streak, bounded per-path `A -> B -> A -> B` edit oscillation, unproductive context-burn counters, and `SpinVerdict` emission | `SpinDetectorCore` (`crates/nessa-guard-core/src/spin_detector.rs`) | None in `crates/` or `src/` (provider/session shells feed normalized `SpinStep` facts) |
| Whether a principal may execute a tool call now | Existing Cedar policy adapters (Gate 18) | `nessa-guard-core` never authorizes or denies calls |

## Complexity and invariants

- `PermissionEvolutionCore<Scope, CAPACITY>::observe` runs in `O(CAPACITY)`
  bounded time and `O(CAPACITY)` stack space with zero heap allocations. Tainted
  scopes (`human_denies > 0` or `post_allow_reversals > 0`) are never evicted
  ahead of clean scopes; if every slot is tainted when a new scope arrives,
  `overflow_had_deny_or_reversal` marks subsequent insertions tainted fail-closed
  so eviction can never re-enable `SuggestScopedAllow` for a previously denied or
  reversed scope.
- `SpinDetectorCore<Id, MAX_PATHS>::observe` runs in `O(MAX_PATHS)` bounded time
  and `O(MAX_PATHS)` stack space with zero heap allocations and overflow-free
  integer `div_ceil` ratio thresholds (`>= 50%` executed fault rate and `>= 25%`
  context window burn).

## Requirements

- **EGUARD-001** [provable]: For every reachable scope state and permission step, `SuggestScopedAllow` fires strictly when `consecutive_human_allows >= 5`, `human_denies == 0`, `cumulative_wait_ms >= 30_000`, `post_allow_reversals == 0`, and `!existing_auto_rule`, and never fires if any prior or current human deny or post-allow reversal occurred, including across bounded-table eviction.
  Required scenarios: no-unsafe-allow-suggestion
- **EGUARD-002** [provable]: For every reachable spin-detector state and step, `SpinVerdict` never triggers on user or policy permission denials (`DeniedByPerson` or `DeniedByPolicy`) or on passing command runs, and permission denials leave both the identical-failure streak and executed-fault counters unchanged.
  Required scenarios: denials-never-trigger-spin
- **EGUARD-003**: Folding permission observations per scope emits `SuggestScopedAllow` once five consecutive unreversed human allows accumulate at least 30,000 ms of wait with zero denies and no existing auto-rule, emits `SuggestPauseAutoRule` when an existing auto-rule accumulates at least two post-allow stop or undo reversals within 60 seconds, and emits `SuggestScopedForbid` on at least three consecutive human denies.
  Required scenarios: scoped-allow-threshold, pause-auto-rule-on-reversals, scoped-forbid-on-consecutive-denies
- **EGUARD-004**: Evaluating bounded tool, edit, and context-usage steps since user input emits `IdenticalFailureStreak` on at least three consecutive executed tool faults for the same `(tool_id, target_fingerprint)` while ignoring denials and non-command reads in between, emits `EditRevertOscillation` on an `A -> B -> A -> B` blob cycle on the same path accompanied by a failing command, and emits `UnproductiveContextBurn` on at least twelve executed tool calls with at least a 50% executed fault rate, zero passing verification commands, and at least 25% context window burn.
  Required scenarios: identical-failure-streak-ignores-denials-and-reads, edit-revert-oscillation-with-failing-command, unproductive-context-burn

## Plan

- [x] `feature-spec` Define `EGUARD-001`..`EGUARD-004`, scope fence, and single-authority boundaries.
- [x] `permission-core` Implement zero-dependency `PermissionEvolutionCore` and `ScopePermissionState` in `crates/nessa-guard-core/src/permission_evolution.rs`.
- [x] `spin-core` Implement generic bounded-ring `SpinDetectorCore<Id, MAX_PATHS>` in `crates/nessa-guard-core/src/spin_detector.rs`.
- [x] `kani-and-tests` Prove `EGUARD-001` and `EGUARD-002` inductively with Kani in `guard_proofs.rs` and cover all required scenarios in `crates/nessa-guard-core/tests/self_evolving_guards.rs`.
