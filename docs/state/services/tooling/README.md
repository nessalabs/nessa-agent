---
id: tooling
title: Build and release tooling
kind: service
status: implemented
summary: "Developer tooling prepares tested agent versions and assembles release artifacts."
parent: nessa
sources:
  - scripts/desktop/prepare-runtime.mjs
  - scripts/desktop/release-assets.mjs
diagramLinks:
  Owner0: "tooling-runtime"
  HostBundle: "tooling-host-bundle"
  Verification: "tooling-verification"
  DemoRun: "tooling-demo-run"
  EvalWorld: "tooling-eval-world"
  SimClock: "tooling-sim-clock"
  SimClockControl: "tooling-sim-clock-control"
  FaultProxy: "tooling-fault-proxy"
  PersonClients: "tooling-person-clients"
  ShrinkLoop: "tooling-shrink-loop"
  EvalPair: "tooling-eval-pair"
  EvalHosted: "tooling-eval-hosted"
  EvalCells: "tooling-eval-cells"
  EvalSandbox: "tooling-eval-sandbox"
---

# Build and release tooling

Developer tooling prepares tested agent versions and assembles release artifacts. These are build and publication operations, rather than running product services.

A complete build manifest does not prove the release was signed, uploaded or installed successfully.

## Owner map

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Owner0["Runtime and release assembly"]
    HostBundle["Headless host bundle"]
    Verification["Verification commands and model evidence"]
    DemoRun["Demo gateway"]
    EvalWorld["Eval world"]
    SimClock["Sim clock"]
    SimClockControl["Sim clock control"]
    FaultProxy["Fault proxy"]
    PersonClients["Eval person clients"]
    ShrinkLoop["Eval shrink loop"]
    EvalPair["Eval pair"]
    EvalHosted["Eval hosted"]
    EvalCells["Eval cells"]
    EvalSandbox["Eval sandbox"]
```

## Browse this area

- [Runtime and release assembly](tooling-runtime.md)
- [Headless host bundle](host-bundle.md)
- [Verification commands and model evidence](verification.md)
- [Demo gateway](demo-run.md)
- [Eval world](eval-world.md)
- [Sim clock](sim-clock.md)
- [Sim clock control](sim-clock-control.md)
- [Fault proxy](fault-proxy.md)
- [Eval person clients](person-clients.md)
- [Eval shrink loop](shrink-loop.md)
- [Eval pair](eval-pair.md)
- [Eval hosted](eval-hosted.md)
- [Eval cells](eval-cells.md)
- [Eval sandbox](eval-sandbox.md)

## Model coverage

Component index. This page groups independent owners; its component arrows are not a lifecycle or a model proof. Open the feature pages for exact checked scope and exclusions.
