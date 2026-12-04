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
  date: 2026-12-03T09:44:58.002Z
  config: tla/services/tooling/DemoRun.cfg
  modelDigest: 8867fc909e3c0ca818fac257f31b69b9b4fffea0d23de2bc31328319d6720e99
  states: 27
  held:
    - TypeOK
    - LinkOnlyWhenWhole
    - ServingIsWhole
    - AskedNeverRuns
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
scripted agent's `demo` scenario answers each kind. A conversation keeps any
number of turns, so the long chat has no upper limit: `large` seeds 1000
turns and `huge` 10000, and `--long-turns` takes any whole number.

## One run

```mermaid
stateDiagram-v2
    [*] --> Starting: temporary folder made, Ctrl-C handler installed
    Starting --> Starting: Ctrl-C / remembered, the start finishes first
    Starting --> Seeding: gateway up, window built
    Starting --> Stopping: gateway fails to start, or up after a Ctrl-C
    Seeding --> Seeding: a chat's turns all complete
    Seeding --> Serving: every chat seeded / sign-in link printed
    Seeding --> Stopping: a turn ends other than completed, or Ctrl-C
    Serving --> Serving: Enter / new sign-in link
    Serving --> Stopping: Ctrl-C
    Stopping --> Stopping: another Ctrl-C, SIGTERM or SIGHUP / ignored
    Stopping --> [*]: gateway closed (SIGKILL after its grace), folders removed
```

## Rules the model checks

[`DemoRun.tla`](../../tla/services/tooling/DemoRun.tla) lets the start fail,
any turn fail, and Ctrl-C, SIGTERM or SIGHUP come at any phase, again while
stopping. The signal handlers stay installed until cleanup has finished, so
a second Ctrl-C cannot cut the cleanup short.

| Rule | Meaning |
|---|---|
| `LinkOnlyWhenWhole` | A sign-in link is printed only after every chat is seeded. |
| `ServingIsWhole` | Serving means the gateway is up and every chat is seeded. |
| `AskedNeverRuns` | After a Ctrl-C nothing seeds or serves, even one that came while the gateway was starting. |
| `StoppedLeavesNothing` | Once stopped, no gateway runs and the temporary folder is gone, however the run ended. |

| Control | Breaks |
|---|---|
| Serve before every chat is seeded | `LinkOnlyWhenWhole`, `ServingIsWhole` |
| A second Ctrl-C while stopping exits at once | `StoppedLeavesNothing` |
| A Ctrl-C while starting is forgotten once the gateway is up | `AskedNeverRuns` |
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
