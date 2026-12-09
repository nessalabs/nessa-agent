---
id: tooling-eval-hosted
title: Eval hosted
kind: statechart
status: proposed
sourceRevision: "5fcd779cc6bc49e571f661f65770d3d0ebb2ef03"
summary: "A hosted world starts an in-process fake OIDC/WorkOS provider before the
  hosted gateway, syncs named non-owner people through the directory and PKCE
  sign-in before the check starts, opens non-owner windows only for issued
  people, keeps the provider up across gateway restarts, and closes windows,
  the gateway, and the provider in order on stop."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/hosted-oidc.ts
  - verification/eval/src/hosted.ts
  - verification/eval/src/person.ts
  - verification/eval/src/world.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/EvalHosted.tla
  config: tla/services/tooling/EvalHosted.cfg
---
# Eval hosted

A hosted world (`gateway.hosted()`) runs a gateway configured with an in-process
fake OIDC/WorkOS identity provider (`verification/eval/src/hosted-oidc.ts`).
The world still owns the gateway process, stops dependents first, kills hung
stops, and sweeps survivors: that lifetime stays on [Eval world](eval-world.md),
and cached person client invalidation across gateway exits stays on
[Eval person clients](person-clients.md). This page owns the ordering between
the identity provider, the hosted gateway, hosted directory provisioning, and
non-owner browser windows (`people.window`).

## Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Preparing
    Preparing --> Starting: start in-process OIDC provider
    Preparing --> Ending: prepare fails / could not start
    Starting --> Provisioning: gateway healthy
    Starting --> Ending: gateway fails to start / could not start
    Provisioning --> Provisioning: add member to directory
    Provisioning --> Provisioning: gateway syncs directory
    Provisioning --> Provisioning: PKCE sign-in issues credential
    Provisioning --> Ending: provisioning fails / could not start
    Provisioning --> Checking: all named people issued
    Checking --> Checking: open or close non-owner window
    Checking --> Checking: restart gateway / provider stays up
    Checking --> Ending: check ends
    Ending --> Ending: close open windows
    Ending --> Ending: stop gateway
    Ending --> Ending: close OIDC provider
    Ending --> Done: nothing left up
    Done --> [*]
```

| Phase | Provider (`idp`) | Gateway | People & Windows | Verdict |
|---|---|---|---|---|
| Preparing | down -> up | down | none | none |
| Starting | up | down -> up | none | none, or `couldNotStart` on failure |
| Provisioning | up | up | each non-owner added to directory -> synced -> issued via PKCE | none, or `couldNotStart` on failure |
| Checking | up (stays up across restarts) | up (may restart) | windows open only for issued people | none until check ends |
| Ending | closes only after gateway is down | stops only after windows close | windows close first | `pass`, `fail`, or `couldNotStart` |
| Done | down | down | no windows open | final verdict |

## Rules the model checks

[`EvalHosted.tla`](../../tla/services/tooling/EvalHosted.tla) checks the
ordering across preparation, provisioning, mid-check restarts, non-owner
windows, and teardown on both success and `couldNotStart` paths.

| Rule | Meaning |
|---|---|
| `GatewayNeedsIdp` | Whenever the hosted gateway is up, its identity provider is up. |
| `IssuedSyncedInDirectory` | Every issued hosted person was first added to the provider directory and synced by the gateway. |
| `CheckOnlyOnceProvisioned` | The check begins only once every named person is issued and both provider and gateway are up. |
| `WindowOpensOnlyForIssued` | A non-owner window opens only during checking for a person who has been issued. |
| `WindowsCloseBeforeGateway` | During teardown, open windows close before the gateway stops. |
| `NothingLeftUpAtDone` | A finished world leaves no provider, no gateway, and no open window. |
| `NoDeadEnd` | Until the world reaches `done`, a next step is always enabled. |
| `AlwaysEnds` | Every hosted world reaches `done` (deep config). |

## Two checks

The bounded check ([`EvalHosted.cfg`](../../tla/services/tooling/EvalHosted.cfg),
`P = {"ada", "bea"}`) explores 110 distinct states (depth 14, 0 errors).

The deep check ([`EvalHostedDeep.cfg`](../../tla/services/tooling/EvalHostedDeep.cfg),
`P = {"ada", "bea", "cal"}`) additionally checks `AlwaysEnds`: 374 distinct
states (depth 18, 0 errors).

## Controls

Each negative control in
[`scripts/state-docs/probes/eval-hosted.mjs`](../../../../scripts/state-docs/probes/eval-hosted.mjs)
weakens one guard in `EvalHosted.tla` and verifies that TLC reports the named
invariant violated.

## Model coverage

Direct model: ordering of the in-process OIDC provider, hosted gateway startup
and restarts, directory sync and PKCE credential issuance for non-owner people,
non-owner browser windows, and teardown.

Excluded: OS process group killing and sweeping ([Eval world](eval-world.md)),
cached client invalidation ([Eval person clients](person-clients.md)), and the
product's internal OIDC token verification ([Hosted sign-in](../auth/auth-hosted-sign-in.md)).
