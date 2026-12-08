---
id: tooling-sim-clock-control
title: Sim clock control
kind: statechart
status: proposed
sourceRevision: "866a68ecf8fb268becb5b2326b7da5e673c69c63"
summary: "The world appends each warp to clock.jsonl with the running totals, a
  participant applies the newest totals it has seen, a participant that
  acknowledges writes what it applied, and the world's warp returns only once
  every acknowledging participant that is up has applied it. A restarted
  participant counts as up only after it applied every warp so far."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - crates/nessa-timer/src/clock.rs
  - crates/nessa-eval-control/src/lib.rs
  - verification/eval/src/clock.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/SimClockControl.tla
  config: tla/services/tooling/SimClockControl.cfg
modelCheck:
  sourceRevision: "866a68ecf8fb268becb5b2326b7da5e673c69c63"
  checker: tlc-1.7.4
  date: 2026-12-08T05:36:07.199Z
  config: tla/services/tooling/SimClockControl.cfg
  modelDigest: 38bc68481c03d1481efa5efefb085016100a4c167f882ef77c057020892c1af8
  states: 736
  held:
    - TypeOK
    - MonoNeverBack
    - WallNeverBack
    - WarpReturnsAfterApplied
    - ReadyHasApplied
    - MonotonicLeavesWall
    - WallWarpMovesBoth
    - NoViewAhead
    - WallNeverAheadOfMono
    - WaitingCanReturn
  broke: []
  unchecked: []
---
# Sim clock control

The [Sim clock](sim-clock.md) page models how sleepers follow one offset.
This page models where the offsets come from. The world is the only writer of
`clock.jsonl` in the control folder. Each warp is one line with its sequence
number, its kind, its amount, and the running totals after it:
`{"seq":3,"kind":"wall","byMs":60000,"monoMs":90000,"wallMs":60000}`. A
participant takes the totals of the newest complete line it has read, so a
line it reads late or twice never moves its view back, and a participant that
starts after some warps catches up with one line.

A participant that acknowledges (the gateway built as the eval binary, and
the clock fixture) writes what it applied to `seen/<process>.json` after it
applied it. The world's `warp` returns once every acknowledging participant
that is up covers the warp. Participants that do not acknowledge yet
(mock-agents) apply warps on their own time.

A restarted participant starts with no offsets. The world deletes its
`seen/` file before it starts it, and counts it as up only once its
acknowledgement, from the process id the world started, covers every warp so
far.

A monotonic warp raises the monotonic total only, so `now()` and every sleep
move and `wall_now()` does not. A wall warp raises both by the same amount,
because time that passed on the wall also passed for every timer. The world
computes the totals, so those two rules are rules about the writer.

## One warp

```mermaid
stateDiagram-v2
    [*] --> Written
    Written --> Pending: the line, with its totals, is in clock.jsonl
    Pending --> Applied: a participant reads it / take the newest totals seen
    Applied --> Acknowledged: an acknowledging participant writes seen/<process>.json
    Acknowledged --> Returned: every acknowledging participant that is up covers it / warp() returns
    Returned --> [*]
```

## One participant

```mermaid
stateDiagram-v2
    [*] --> Up
    Up --> Up: apply the newest totals / acknowledge them
    Up --> Starting: killed and restarted / offsets reset, seen file deleted
    Starting --> Starting: read clock.jsonl / apply the newest totals
    Starting --> Up: its acknowledgement covers every warp so far
```

## Rules the model checks

[`SimClockControl.tla`](../../tla/services/tooling/SimClockControl.tla) lets the
world warp at any time, delivers each line to each participant in any order,
lets acknowledging participants (`Ackers`) acknowledge whenever they like,
lets other participants (`Others`) only apply, and restarts participants.

| Rule | Meaning |
|---|---|
| `MonoNeverBack` | While a participant is up, its monotonic view never goes back, even when an older line arrives late. |
| `WallNeverBack` | While a participant is up, its wall view never goes back. |
| `WarpReturnsAfterApplied` | The world's warp returns only once every acknowledging participant has applied it. |
| `ReadyHasApplied` | A restarted acknowledging participant counts as up only once it applied every warp so far. |
| `MonotonicLeavesWall` | The world's monotonic warp does not raise the wall total. |
| `WallWarpMovesBoth` | The world's wall warp raises both totals by the same amount. |
| `NoViewAhead` | No participant's view is ahead of the world's totals. |
| `WallNeverAheadOfMono` | No participant's wall offset is ahead of its monotonic offset. |
| `WaitingCanReturn` | Once every line is applied and acknowledged, every waiting warp can return. |
| `WarpEventuallyReturns` | Every warp the world waits on returns (deep run only, under the fairness in `Spec`). |

The first six are rules about one step, kept in `slipped` as on the Sim clock
page.

## Two checks

The page's own check uses one acknowledging participant, warps adding up to
2, real time up to 1 and one restart.
[`SimClockControl.cfg`](../../tla/services/tooling/SimClockControl.cfg)
finishes at 736 distinct states. The deep run adds a participant that does
not acknowledge and warps adding up to 3, and holds every rule,
`WarpEventuallyReturns` included, at 61,812 distinct states with no error, in
17 seconds on two workers (TLC 1.7.4). From `docs/state/tla/services/tooling`:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config SimClockControlDeep.cfg SimClockControl.tla
```

## Controls

| Control | Breaks |
|---|---|
| A participant acknowledges a line before it applies it | `WarpReturnsAfterApplied` |
| The world returns once any acknowledgement exists | `WarpReturnsAfterApplied` |
| A late line replaces the monotonic offset | `MonoNeverBack` |
| A late line replaces the wall offset | `WallNeverBack` |
| A monotonic warp moves the wall clock | `MonotonicLeavesWall` |
| A wall warp moves only the wall clock | `WallWarpMovesBoth` |
| A restarted participant counts as up before it applies the warps so far | `ReadyHasApplied` |
| A restart keeps the old acknowledgement | `ReadyHasApplied` |

The controls are in
[`scripts/state-docs/probes/sim-clock-control.mjs`](../../../../scripts/state-docs/probes/sim-clock-control.mjs).

## Model coverage

Direct model: warps of both kinds, late and reordered lines, each
participant's apply and acknowledgement, restarts, and the world's wait.

Excluded: sleepers (the [Sim clock](sim-clock.md) page), jitter, and how a
line is read from the file. A reader skips a last line with no newline (still
being written) and reads it on its next poll.
