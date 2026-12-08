---
id: tooling-sim-clock
title: Sim clock
kind: statechart
status: proposed
sourceRevision: "ea562d80913bc3d4981702410a51a1bb339ea1e9"
summary: "A warp moves every process's clock forward; a sleeper never wakes
  before its deadline, a process's view never goes back, an interval never
  bursts, and a sleeper whose deadline a warp passed wakes without real time."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - crates/nessa-timer/src/clock.rs
  - crates/nessa-timer/src/clock/sim.rs
  - verification/eval/src/time.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/SimClock.tla
  config: tla/services/tooling/SimClock.cfg
modelCheck:
  sourceRevision: "ea562d80913bc3d4981702410a51a1bb339ea1e9"
  checker: tlc-1.7.4
  date: 2026-12-08T00:08:11.368Z
  config: tla/services/tooling/SimClock.cfg
  modelDigest: 94aca0024b0b240ddf71199c3f213708faec537eacf71d1d98df74b203a04c08
  states: 909
  held:
    - TypeOK
    - WakeNeverEarly
    - ViewNeverBack
    - NoBurst
    - DueSleeperNeverStuck
  broke: []
  unchecked: []
---
# Sim clock

A gateway built with `sim-clock` lets an eval warp time forward instead of
waiting. Each warp raises one offset, and a notice of the new offset reaches
every process. Notices can arrive late and in any order; a process keeps the
newest offset it has seen. A sleeper subscribes to notices, then reads the
offset, then arms its timer for the real time still left. A notice that
arrives while it sleeps re-arms it. An interval is a sleeper that sleeps again
after each wake and reads the offset again each time. The clock seam is in
the [evaluation suite design](../../../design/eval-suite.md#clock-seam).

## One sleeper

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Reading: sleep(d) / subscribe, read the offset, deadline = view + d (+ jitter)
    Reading --> Armed: arm the timer for deadline - offset read
    Armed --> Armed: a warp notice / re-arm with the newest offset
    Armed --> Idle: real time reaches the armed deadline / wake
    Armed --> Reading: an interval wakes / next tick after the current view
    Armed --> Woken: an interval's last round
    Woken --> [*]
```

## Rules the model checks

[`SimClock.tla`](../../tla/services/tooling/SimClock.tla) runs real time and
warps together, delivers each notice to each process in any order, and lets
re-arming happen per sleeper at any time.

| Rule | Meaning |
|---|---|
| `WakeNeverEarly` | No sleeper wakes before the deadline it asked for; jitter only lengthens a sleep. |
| `ViewNeverBack` | A process's view of time never goes back, even when an older notice arrives late. |
| `NoBurst` | After an interval fires, its next tick lies after the current view. |
| `DueSleeperNeverStuck` | A sleeper whose deadline the view has passed can always wake, re-arm or take a notice without real time moving. |
| `DueSleeperWakesWithoutRealTime` | Such a sleeper does wake (deep run only, under the fairness in `Spec`). Real time is bounded, so a missed warp shows as a sleeper that never wakes. |

The first three are rules about one step. The model keeps the names of the
step rules a step broke in `slipped`, so the checker reports them as invariants
with a path. `slipped` stays empty in every correct behavior. `DueSleeperNeverStuck`
is the part of the liveness rule that a bounded check can see: a due sleeper
with no step left would wait for real time forever.

## Two checks

The page's own check runs through the state-docs checker, which stops at 2,000
distinct states and 20 seconds. It uses one process holding both sleepers (an
interval `s1` and a sleeper `s2`), real time up to 1, warps up to 2, a sleep of
1 with jitter 1, a period of 1 and two rounds. `ControlScope` lets only one
sleeper be reading or armed at a time and stops a behavior at its first broken
step rule. [`SimClock.cfg`](../../tla/services/tooling/SimClock.cfg) finishes
at 909 distinct states.

The deep run uses the plan's clock: two processes (`s1` on the gateway, `s2`
on the agent), real time up to 4, warps up to 3, sleeps up to 2 with jitter 1,
a period of 2 and two rounds, out-of-order notices, and no `ControlScope`. It
holds every rule, the liveness rule included, at 2,830,513 distinct states,
depth 27, with no error, in 9 minutes 40 seconds on two workers (TLC 1.7.4).
From `docs/state/tla/services/tooling`:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config SimClockDeep.cfg SimClock.tla
```

## Controls

Each control weakens one guard in the model. All seven break the rule named
under the page's own bounded check.

| Control | Breaks |
|---|---|
| A sleeper subscribes to warps after reading the offset | `DueSleeperNeverStuck` |
| A warp notice does not re-arm the timer | `DueSleeperNeverStuck` |
| The timer fires one tick early | `WakeNeverEarly` |
| Jitter can shorten a sleep | `WakeNeverEarly` |
| An interval bursts missed ticks after a warp | `NoBurst` |
| A late warp notice moves a process's view back | `ViewNeverBack` |
| An interval re-sleeps on the offset it had before | `DueSleeperNeverStuck` |

The controls are in
[`scripts/state-docs/probes/sim-clock.mjs`](../../../../scripts/state-docs/probes/sim-clock.mjs).
The deep run of the plan broke `DueSleeperWakesWithoutRealTime` with the three
controls that break `DueSleeperNeverStuck` here.

## Model coverage

Direct model: warps, late and reordered notices, one sleeper's subscribe, read,
arm, re-arm and wake, and an interval's next tick.

Excluded: wall-clock warps, `timeout` (a sleep raced with work), the window's
Playwright clock, and participants a warp cannot reach.

The `sim-clock` feature of `nessa-timer` builds it: `clock/sim.rs` keeps the
offsets and the notices, and `clock.rs` gives `Sleep`, `Timeout` and
`Interval` the sleeper above (subscribe, read, arm for the real time left,
re-arm on a notice). An interval skips missed ticks only when a warp moved the
offset since its last tick; a tick late for any other reason follows its
missed-tick behavior, as in every build. A deadline past what an `Instant` can
hold waits 30 years instead of overflowing. The Rust tests in
`crates/nessa-timer/tests/sim_clock.rs` and the fixture scenarios in
`verification/eval/src/clock.test.ts` check that code against the rules here.
