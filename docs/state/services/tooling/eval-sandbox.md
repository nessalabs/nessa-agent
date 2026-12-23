---
id: tooling-eval-sandbox
title: Eval sandbox
kind: statechart
status: proposed
sourceRevision: "ac0ec733f02cecd7e5094f6bd6f97bf3a242cf6e"
summary: "A root sandbox world starts host Unix-domain forward bridges before
  the gateway, runs isolated netns sandbox runners recorded under runner.pid,
  reaps orphaned runners via leaves on stop, and closes bridges last."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/sandbox.ts
  - verification/eval/src/sandbox-netns-inside.ts
  - verification/eval/src/world.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/EvalSandbox.tla
  config: tla/services/tooling/EvalSandbox.cfg
---
# Eval sandbox

A root sandbox world (`gateway.sandbox()`) runs a gateway configured with
`NESSA_SANDBOX_PROVIDER=local-process` and a runner wrapper with its own mounts,
network and processes (`unshare -m`, then `unshare -n --pid`), bridged back to the gateway's port
over Unix-domain sockets. The process supervisor lifetime stays on
[Eval world](eval-world.md); this page owns the ordering between the host
forward bridge, the gateway, and sandbox runner leaf processes.

The wrapper installs each of the world's mock agents where the product looks for
it. `runner.pid` names the outer `unshare`: ending it ends every process in that
sandbox, and no other sandbox can reach them.

## Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Preparing
    Preparing --> Starting: start host forward bridge
    Preparing --> Ending: prepare fails / could not start
    Starting --> Checking: sandbox gateway healthy
    Starting --> Ending: gateway fails to start / could not start
    Checking --> Checking: spawn or stop isolated runner
    Checking --> Checking: kill or restart gateway / runners may outlive
    Checking --> Ending: check ends
    Ending --> Ending: stop gateway
    Ending --> Ending: reap recorded runners via leaves
    Ending --> Ending: close host forward bridge
    Ending --> Done: nothing left up
    Done --> [*]
```

## Rules the model checks

[`EvalSandbox.tla`](../../tla/services/tooling/EvalSandbox.tla) checks:

| Rule | Meaning |
|---|---|
| `GatewayNeedsBridge` | Whenever the sandbox gateway is up, its host forward bridge is up. |
| `RunnersNeedBridge` | Whenever any isolated runner is up, the host forward bridge is up. |
| `CheckOnlyWhenReady` | The check begins only once both the bridge and gateway are up. |
| `BridgeClosesLast` | The host forward bridge closes only after the gateway is down and all runners are reaped. |
| `NothingLeftUpAtDone` | A finished world leaves no bridge, no gateway, and no runner running. |
| `NoDeadEnd` | Until `done`, a next step is always enabled. |
| `AlwaysEnds` | Every sandbox world reaches `done` (deep config). |

## Controls

Each negative control in
[`scripts/state-docs/probes/eval-sandbox.mjs`](../../../../scripts/state-docs/probes/eval-sandbox.mjs)
weakens one guard in `EvalSandbox.tla` and verifies that TLC reports the named
invariant violated.

## Model coverage

Direct model: ordering of host forward bridges, gateway startup/kill/restart,
isolated runner leaf tracking and reaping, and teardown.

Excluded: OS process group killing and sweeping ([Eval world](eval-world.md))
and the product's internal sandbox runner protocol.
