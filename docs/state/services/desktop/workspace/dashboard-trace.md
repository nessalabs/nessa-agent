---
id: desktop-workspace-dashboard-trace
title: Trace a dashboard number
kind: statechart
status: implemented
parent: desktop-workspace
summary: A dashboard's trace panel shows where one number comes from (its
  formula, source and rows), steps into the numbers that formula used and back,
  can fill the dashboard, and keeps only traces that still exist when the file
  is replaced.
sourceRevision: "11517707cf8b9225695cecb9cef7990e7cb153c6"
sources:
  - design/features/desktop/traceable-dashboards.md
  - docs/state/tla/services/desktop/workspace/DashboardTrace.tla
  - src/desktop/workspace/model/dashboard/trace-selection.ts
  - src/desktop/workspace/model/dashboard/trace-selection.test.ts
  - src/desktop/workspace/ui/artifacts/dashboard/dashboard-artifact.tsx
  - src/desktop/workspace/ui/artifacts/dashboard/trace-panel.tsx
  - src/desktop/workspace/ui/artifacts/dashboard/traced.tsx
  - src/desktop/workspace/ui/artifacts/dashboard/dashboard-blocks.tsx
  - verification/eval/desktop/stories/dashboard-trace-published.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/DashboardTrace.tla
  config: tla/services/desktop/workspace/DashboardTrace.cfg
modelCheck:
  sourceRevision: "c3bcf52a10e0e2c7d9e67518e0bfe5ec9b3befea"
  checker: tlc-1.7.4
  date: 2026-12-17T08:55:13.143Z
  config: tla/services/desktop/workspace/DashboardTrace.cfg
  modelDigest: 2b3ee1fbb4b47c839717931695441c3ea9ff959535d692e2cd0a90256cda60b2
  states: 251
  held:
    - NoRepeat
    - NeverFullEmpty
    - ShownExist
    - DrillFills
  broke: []
  unchecked: []
---
# Trace a dashboard number

Every number on a dashboard is a button. Clicking one opens the trace panel
beside the dashboard: what the number means, the code that worked it out, the
source it read (with the script that pulls it) and the rows it used. A ratio's
inputs are numbers too; clicking one steps into its trace, and Back steps out.
The panel can fill the dashboard so a long formula or a large row list reads
whole, and a card's title drills straight into its rows at full size.

A number that cannot be worked out (a loop, an input with no value, or a file past
the evaluation budget of
[DASHBOARD-007](../../../../../design/features/desktop/traceable-dashboards.md))
is a dash, and the dash is a button too: its trace names why. Its trace lists
the metrics it was worked out from, so a reason can be followed to its cause.
A trace opened from the keyboard appears without the panel's fade; the
dashboard remembers only whether the last press was a key or a pointer,
outside the selection, and each panel reads it once, when it opens.

The window keeps one value for this, the selection: the version of the file it
was made for, the traces shown (the last is in front) and whether the panel
fills the dashboard. One reducer, `nextSelection`, makes every change.

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Beside: open(target) / shown = [target]
    Closed --> Full: drill(target) / shown = [target]
    Beside --> Closed: close, back from the only trace, open of the shown target
    Beside --> Beside: follow(input) / push it; back / pop it; open(other) / shown = [other]
    Beside --> Full: maximize, drill(target)
    Full --> Beside: restore, Escape
    Full --> Full: follow, back with a trace left, drill(target)
    Full --> Closed: close, back from the only trace
    Beside --> Beside: replaced / keep traces that still exist
    Full --> Full: replaced / keep traces that still exist
```

## What holds

- The same trace never sits twice in a row in what is shown.
- The panel never fills the dashboard with nothing in it: any change that
  leaves nothing shown also leaves full size.
- Drill shows only its target, at full size.
- When the published file is replaced, the selection takes the new version and
  keeps only traces whose metric (and part) the new file still has, in order.
- Escape restores a full-size panel first, then closes it.

## Evidence

[The reducer's test](../../../../../src/desktop/workspace/model/dashboard/trace-selection.test.ts)
also plays every run of five events over three targets (open, follow and drill of
each, back, close, maximize, restore, and two file replacements) and checks
every invariant above after each event. The
[story](../../../../../verification/eval/desktop/stories/dashboard-trace-published.ts)
publishes a dashboard from a mock agent, opens it from its chat card, traces a
number, fills the dashboard and steps out with Escape in a real window.

## Model coverage

Disposition: direct.
[DashboardTrace.tla](../../../tla/services/desktop/workspace/DashboardTrace.tla)
models the selection over two numbers, traces three deep and two file
replacements that may drop any numbers, and checks NoRepeat, NeverFullEmpty,
ShownExist and DrillFills. Its controls (a follow that pushes the trace already
in front, a close that keeps full size, a replacement that keeps every trace, a
drill that keeps the traces behind it) each break the rule they guard. The
reducer's exhaustive test checks the same rules on the code.

Excluded: running a source's script on its schedule. The run state shown today
is given by the caller; the runner will get its own model when it is built.
