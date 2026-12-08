---
id: tooling-shrink-loop
title: Eval shrink loop
kind: statechart
status: proposed
sourceRevision: "418e79d5e9bac1e0aadc02aba165435ea1a87af5"
summary: "A failing model run's trace is shrunk by rerunning smaller candidates
  in fresh worlds: a candidate is kept only when a rerun reproduces the same
  broken invariant, dropped only after every one of its tries missed, reruns
  stop at a budget, and the trace written as a story is the smallest one
  reproduced."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/shrink.ts
  - verification/eval/src/model-run.ts
  - verification/eval/src/run.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/ShrinkLoop.tla
  config: tla/services/tooling/ShrinkLoop.cfg
modelCheck:
  sourceRevision: "418e79d5e9bac1e0aadc02aba165435ea1a87af5"
  checker: tlc-1.7.4
  date: 2026-12-08T15:54:43.434Z
  config: tla/services/tooling/ShrinkLoop.cfg
  modelDigest: 9c6c8b271f7eb3a9b09da9d7e3ea82a90e5c35f8b817af185c7de95f77ba587d
  states: 660
  held:
    - TypeOK
    - BestFails
    - BestShrinks
    - TriesBounded
    - WithinBudget
    - RejectsAfterEveryTry
    - WrittenIsBest
    - NothingAfterDone
    - DoneIsLocalMinimum
    - NoDeadEnd
  broke: []
  unchecked: []
---
# Eval shrink loop

A model run picks its actions from its seed and gives each step a seed of its
own, recorded in the run's trace with the step. When an invariant breaks, the
runner shrinks that trace: it reruns smaller candidates, each in a fresh world,
replaying each kept step with its recorded seed. A seed fixes the plan, not the
interleaving of real processes, so a candidate that misses once may still hold
the failure; each candidate gets several tries. The contract is in the
[evaluation suite design](../../../design/eval-suite.md).

## One shrink

```mermaid
stateDiagram-v2
    [*] --> Choosing
    Choosing --> Trying: a smaller candidate not yet dropped
    Trying --> Choosing: a rerun breaks the same invariant / keep the candidate
    Trying --> Trying: a rerun misses, tries left
    Trying --> Choosing: the last try misses / drop the candidate
    Trying --> Written: the budget or the check's deadline runs out
    Choosing --> Written: no single step can go, or the budget is spent
    Written --> [*]
```

A candidate is the best trace so far with a chunk of steps taken out, halves
first, then smaller chunks down to single steps. A rerun reproduces only when
the same invariant breaks; another invariant breaking, or none, is a miss. A
rerun the check's deadline stopped is neither: the shrink ends and keeps what
it has. A step the replay cannot take (its action is not enabled any more) is
skipped and listed, so replay is best effort. When the shrink ends, the runner
writes the smallest trace reproduced as a story file in `<out>/shrunk/`, which
replays those steps under the quiet profile and fails while the bug is there.

## Rules the model checks

[`ShrinkLoop.tla`](../../tla/services/tooling/ShrinkLoop.tla) hides which steps
the failure needs, lets any rerun of a candidate that holds them reproduce or
miss, and lets the shrink propose any smaller candidate not yet dropped.

| Rule | Meaning |
|---|---|
| `BestFails` | The trace kept always holds every step the failure needs. |
| `BestShrinks` | The trace kept is made of the original's steps. |
| `TriesBounded` | A candidate is never tried more times than its tries. |
| `WithinBudget` | Reruns never pass the budget. |
| `RejectsAfterEveryTry` | A candidate is dropped only after all its tries missed. |
| `WrittenIsBest` | The story is written once, at the end, from the trace kept. |
| `NothingAfterDone` | Nothing is tried after the story is written. |
| `DoneIsLocalMinimum` | With budget left, the shrink ends only when no single step can go. |
| `NoDeadEnd` | Until the story is written, some step is always possible. |

`RejectsAfterEveryTry` is a rule about one step; the model keeps whether a
step broke it in `early`, so the checker reports it as an invariant.

## Two checks

The page's own check runs through the state-docs checker, which stops at 2,000
distinct states: three steps, a budget of three reruns and three tries
([`ShrinkLoop.cfg`](../../tla/services/tooling/ShrinkLoop.cfg)), 660 distinct
states. The deep run has four steps and a budget of eight: 170,336 distinct
states, depth 15, no error (TLC 1.7.4). From `docs/state/tla/services/tooling`:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 4 -config ShrinkLoopDeep.cfg ShrinkLoop.tla
```

## Controls

Each control weakens one guard in the model, and each breaks the rule named
under the page's own bounded check.

| Control | Breaks |
|---|---|
| A candidate is kept without reproducing the failure | `BestFails` |
| A candidate is dropped after its first miss | `RejectsAfterEveryTry` |
| Reruns go on past the budget | `WithinBudget` |
| The story file is written from the original trace | `WrittenIsBest` |
| Shrinking stops with budget left before every single step was tried | `DoneIsLocalMinimum` |

The controls are in
[`scripts/state-docs/probes/shrink-loop.mjs`](../../../../scripts/state-docs/probes/shrink-loop.mjs).

## Model coverage

Direct model: one shrink of one failing trace, with reruns that reproduce or
miss and a rerun budget.

Excluded: how a candidate's world starts and stops, which
[Eval world](eval-world.md) owns; the chunk order (any smaller candidate is
allowed); and what an action does on replay. The code's evidence is
`shrink.test.ts` (the loop against a fake rerun) and the shrink and replay
tests in `model-run.test.ts` (real worlds, a seeded failure shrunk to its two
needed steps, the story file loaded beside its model run).
