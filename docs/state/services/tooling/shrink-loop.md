---
id: tooling-shrink-loop
title: Eval shrink loop
kind: statechart
status: proposed
sourceRevision: "732a35746726dfcb112566602de30607658e3130"
summary: "A failing model run's trace is replayed whole, then shrunk by
  rerunning smaller candidates in fresh worlds: no story unless a replay broke
  the invariant again, a candidate is kept only when a rerun reproduces the same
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
  sourceRevision: "732a35746726dfcb112566602de30607658e3130"
  checker: tlc-1.7.4
  date: 2026-12-08T16:27:59.904Z
  config: tla/services/tooling/ShrinkLoop.cfg
  modelDigest: 2ea9d38b4efc4ffc7fb97b10db323755808c6498dd71fa2990bbc6a6e381377f
  states: 1108
  held:
    - TypeOK
    - BestFails
    - StoryOnlyWhenReproduced
    - BestShrinks
    - TriesBounded
    - WithinBudget
    - RejectsAfterEveryTry
    - WrittenIsBest
    - NothingAfterDone
    - DoneIsLocalMinimum
    - AbortOnlyEnds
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
    [*] --> Confirming
    Confirming --> Choosing: a replay of the whole trace breaks the same invariant
    Confirming --> Confirming: a replay misses, tries left
    Confirming --> NotShrunk: every try missed / no story
    Confirming --> NotShrunk: the check's deadline or the shrink's cap passes
    NotShrunk --> [*]
    Choosing --> Trying: a smaller candidate not yet dropped
    Trying --> Choosing: a rerun breaks the same invariant / keep the candidate
    Trying --> Trying: a rerun misses, tries left
    Trying --> Choosing: the last try misses / drop the candidate
    Trying --> Written: the budget runs out
    Choosing --> Written: no single step can go, or the budget is spent
    Choosing --> Written: the check's deadline or the shrink's cap passes / unsettled
    Trying --> Written: the check's deadline or the shrink's cap passes / unsettled
    Written --> [*]
```

The shrink first replays the whole recorded trace, with the same tries. A
failure the seeds do not fix (timing between real processes, say) may not come
back; then nothing is shrunk, no story is written, and the case's detail says
so. A shrink runs only for a failure whose world otherwise stopped clean: when
the world itself failed, that is the case's result and nothing is replayed.

A candidate is the best trace so far with a chunk of steps taken out, halves
first, then smaller chunks down to single steps; after a kept candidate the
pass goes on from the same place. A rerun reproduces only when
the same invariant breaks; another invariant breaking, or none, is a miss. When
the check's deadline passes, or the shrink's own five minutes run out, the
shrink ends before its next rerun, unsettled, and keeps what it has. A
rerun the deadline cut short is not a miss: it neither drops a candidate nor
says the trace did not come back, as the model's `Abort` never counts a miss. A step the replay cannot take (its action is not enabled any more) is
skipped and listed, so replay is best effort. When the shrink ends, the runner
writes the smallest trace reproduced as a story file in `<out>/shrunk/`, which
replays those steps under the runner's story profile and fails while the bug is
there. Only the last attempt of a check is shrunk; a retry that fails again
does not shrink twice.

## Rules the model checks

[`ShrinkLoop.tla`](../../tla/services/tooling/ShrinkLoop.tla) hides which steps
the failure needs, lets any rerun of a candidate that holds them reproduce or
miss, and lets the shrink propose any smaller candidate not yet dropped. Its
`replayable` flag stands for a failure the seeds do fix; when it is false, no
replay reproduces.

| Rule | Meaning |
|---|---|
| `BestFails` | Once the whole trace reproduced, the trace kept always holds every step the failure needs. |
| `StoryOnlyWhenReproduced` | A story is written only after a replay broke the invariant again. |
| `BestShrinks` | The trace kept is made of the original's steps. |
| `TriesBounded` | A candidate is never tried more times than its tries. |
| `WithinBudget` | Reruns never pass the budget. |
| `RejectsAfterEveryTry` | A candidate is dropped only after as many misses in a row as it has tries. |
| `WrittenIsBest` | The story is written once, at the end, from the trace kept. |
| `NothingAfterDone` | Nothing is tried after the story is written. |
| `DoneIsLocalMinimum` | With budget left and no abort, the shrink ends only when no single step can go. |
| `AbortOnlyEnds` | An abort ends the shrink and writes the trace kept. |
| `NoDeadEnd` | Until the story is written, some step is always possible. |

`RejectsAfterEveryTry` is a rule about one step; the model keeps the misses
counted at the last drop in `missesAtReject`, so the checker reports it as an
invariant. `Abort` is the check's deadline: it can end the shrink at any point,
and `WrittenIsBest` still holds after it.

## Two checks

The page's own check runs through the state-docs checker, which stops at 2,000
distinct states: three steps, a budget of three reruns and three tries
([`ShrinkLoop.cfg`](../../tla/services/tooling/ShrinkLoop.cfg)), 1,108 distinct
states. The deep run has four steps and a budget of eight: 247,961 distinct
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
| An abort writes the original trace instead of the best one | `WrittenIsBest` |
| An abort writes a story though the replay never broke the invariant | `StoryOnlyWhenReproduced` |

The controls are in
[`scripts/state-docs/probes/shrink-loop.mjs`](../../../../scripts/state-docs/probes/shrink-loop.mjs).

## Model coverage

Direct model: one shrink of one failing trace, with reruns that reproduce or
miss and a rerun budget.

Excluded: how a candidate's world starts and stops, which
[Eval world](eval-world.md) owns; the chunk order (any smaller candidate is
allowed); and what an action does on replay. The code's evidence is
`shrink.test.ts` (the loop against a fake rerun: a trace that never
reproduces, 50-step traces with up to five needed steps settling at the
runner's limits, and an abort). With more needed steps, 80 reruns may not
settle, and the detail says so and the shrink and replay tests
in `model-run.test.ts` (real worlds: live steps drawing from their recorded
seeds, a seeded failure shrunk to its two needed steps, a candidate that breaks
another invariant counted as a miss, an abort mid-shrink, no shrink for a world
that did not stop clean or a failure that does not come back, and the story
file loaded and run beside its model run) and `run.test.ts` (a run failing on
every retry shrunk once, the detail only on the cases the failure carried, and
the shrink's cap).
