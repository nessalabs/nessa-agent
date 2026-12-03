---
id: tooling-demo-run
title: Demo gateway
kind: operation
status: implemented
sourceRevision: "008dc5a7ca8a7cee4c8d0fc8c9c230ed6e3801e8"
summary: "`pnpm demo` starts a gateway on scripted agents, seeds made-up
  projects and chats from a seed, and only then prints a sign-in link; any stop
  removes the gateway and its temporary folder."
parent: tooling
sources:
  - verification/desktop/scripts/demo.mjs
  - verification/desktop/scripts/lib/demo-plan.mjs
  - verification/desktop/scripts/lib/demo-seed.mjs
  - scripts/mcp-test-server/scenarios/demo.mjs
  - verification/desktop/scripts/stress-steps/longChat.mjs
diagramLinks: {}
model:
  spec: tla/services/tooling/DemoRun.tla
  config: tla/services/tooling/DemoRun.cfg
modelCheck:
  sourceRevision: "008dc5a7ca8a7cee4c8d0fc8c9c230ed6e3801e8"
  checker: tlc-1.7.4
  date: 2026-12-03T09:32:07.428Z
  config: tla/services/tooling/DemoRun.cfg
  modelDigest: 3e59ec52d07abf720cd47f7aada65225696fbf4036034a6456e94e60ad998e37
  states: 17
  held:
    - TypeOK
    - LinkOnlyWhenWhole
    - ServingIsWhole
    - StoppedLeavesNothing
  broke: []
  unchecked: []
---
# Demo gateway

`pnpm demo` (or `just demo`) runs the real gateway with the scripted agent
from the stress suite in place of Claude and Codex, fills it with projects and
chats made up from a seed, and prints a one-time sign-in link to the window it
serves. The same seed gives the same demo. Pressing Enter prints a new link;
Ctrl-C stops it.

The plan (`lib/demo-plan.mjs`) is pure: a size (`small`, `medium`,
`large`, `huge`) and overrides give projects, their chats, loose chats and
one long chat. Each prompt names one kind of demo turn (code, tool runs, a
diff, a plan, an essay with a table, a mix, a short answer), and the
scripted agent's `demo` scenario answers each kind. The long chat is capped
at 1024 turns, the most a session keeps.

## One run

```mermaid
stateDiagram-v2
    [*] --> Starting: temporary folder made, Ctrl-C handler installed
    Starting --> Seeding: gateway up, window built
    Starting --> Stopping: gateway fails to start, or Ctrl-C
    Seeding --> Seeding: a chat's turns all complete
    Seeding --> Serving: every chat seeded / sign-in link printed
    Seeding --> Stopping: a turn ends other than completed, or Ctrl-C
    Serving --> Serving: Enter / new sign-in link
    Serving --> Stopping: Ctrl-C
    Stopping --> [*]: gateway closed, folder removed
```

## Rules the model checks

[`DemoRun.tla`](../../tla/services/tooling/DemoRun.tla) lets the start fail,
any turn fail, and an interrupt come at any phase.

| Rule | Meaning |
|---|---|
| `LinkOnlyWhenWhole` | A sign-in link is printed only after every chat is seeded. |
| `ServingIsWhole` | Serving means the gateway is up and every chat is seeded. |
| `StoppedLeavesNothing` | Once stopped, no gateway runs and the temporary folder is gone, however the run ended. |

| Control | Breaks |
|---|---|
| Serve before every chat is seeded | `LinkOnlyWhenWhole`, `ServingIsWhole` |
| An interrupt while seeding exits without stopping the gateway | `StoppedLeavesNothing` |
| Stopping keeps the temporary folder | `StoppedLeavesNothing` |

The controls are in
[`scripts/state-docs/probes/demo-run.mjs`](../../../../scripts/state-docs/probes/demo-run.mjs).
The plan's determinism, ranges, kind rotation and refusals are property-tested
over a grid of sizes, seeds and agents in `lib/demo-plan.test.mjs`.

## Model coverage

Direct model: one run's start, seeding, serving and stop, with failures and
interrupts at every phase.

Excluded: what the window does with the seeded chats, which the stress step
`longChat` checks in a browser (every turn shows once and in order, the
reader's place holds while earlier turns load, a diff opens, Jump to Latest).
