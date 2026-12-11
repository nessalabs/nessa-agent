---
id: gateway-standard-agent-sign-in
title: Learn whether a catalog agent is signed in
kind: statechart
status: implemented
parent: gateway
summary: A catalog (standard-acp) agent has no sign-in file Nessa knows how to
  read, so the gateway asks the agent itself. It opens one empty session in a
  scratch folder through the normal launch, and keeps the answer for the launch
  it ran. Setup shows the agent ready only while that answer says signed in for
  the launch the gateway would run now. Only an authenticated Re-check or status
  read starts a probe, one at a time per agent.
sources:
  - docs/state/tla/services/gateway/StandardSignInProbe.tla
  - crates/nessa-gateway/src/agents/application/standard_sign_ins.rs
  - crates/nessa-gateway/src/agents/application/readiness_cache.rs
  - crates/nessa-gateway/src/product/agent_runtime.rs
  - crates/nessa-server/src/composition/current_agent.rs
  - crates/nessa-server/src/composition/local_auth.rs
  - verification/eval/turns/stories/registry-standard-agent-sign-in.ts
sourceRevision: "e8ae3e5dd2b70899f4d10df41563112131c286e4"
model:
  spec: tla/services/gateway/StandardSignInProbe.tla
  config: tla/services/gateway/StandardSignInProbe.cfg
  steps:
    Recheck: An authenticated Re-check asks about the agent. With no probe running
      one starts; with one running, another is owed after it.
    StatusRead: An authenticated status read asks the same, unless the kept answer
      already says signed in for the current launch.
    Observe: The probe opens its session, and the agent answers whether it is signed in.
    Land: The probe keeps its answer for the launch it ran, and starts the owed
      probe if there is one.
    LandUndetermined: The probe ends without an answer (refused, timed out, or the
      agent failed), and keeps that.
    LaunchChange: The launch the gateway would run changes, such as a new digest or
      another program found.
    WorldChange: The person signs in or out outside Nessa.
    RouteRead: The unauthenticated setup route reads readiness and starts nothing.
diagramLinks: {}
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-11T20:02:31.486Z
  config: tla/services/gateway/StandardSignInProbe.cfg
  modelDigest: 700900ec60271ca3eb11395f9b2b476f3117d48e7c55f18b40889932c28b079d
  states: 474
  held:
    - TypeOK
    - ReadyMeansProbedSignedIn
    - RecheckSettlesFresh
    - AtMostOneProbe
    - RouteNeverProbes
  broke: []
  unchecked: []
---
# Learn whether a catalog agent is signed in

Setup's `ready` promises that a new chat on the agent would start and be
signed in. For a compiled agent the gateway reads the agent's own sign-in
store or asks its status command. A catalog agent (`standard-acp`) has
neither: the catalog entry names a program and its arguments, and nothing
about where it keeps its account. ACP itself is the one thing every such agent
answers: `session/new` fails with `-32000` (Authentication required) when the
agent is signed out.

## Who owns what

- **The answer**: `StandardSignIns`, one per gateway. Per agent it keeps the
  last answer (`signed in`, `signed out`, or `undetermined`) with the launch it
  ran under (the launch digest and the resolved program), whether a probe is
  running, and whether another is owed after it. All of it changes under one
  lock.
- **The probe**: composition opens the agent exactly as a chat would (the same
  catalog admission, host program, environment and account gate), in a new
  empty scratch folder with no MCP servers, waits a bounded time for the
  session, then drops it, which ends the process. A session means signed in,
  `AuthenticationRequired` means signed out, and anything else (refused,
  timed out, the agent failed) is undetermined.
- **When a probe starts**: only from the authenticated
  `agents.recheckRuntimes` (always) and `agents.runtimeStatus` (only while the
  kept answer is not signed in for the current launch). Never from
  `GET /onboarding/agents` or the readiness cache's own timers: opening a
  session starts the agent, and the route is unauthenticated (C7).
- **Readiness**: the readiness cache asks the catalog listing, not the compiled
  list. For a catalog agent it reads installed from `HostRuntimes` (the
  program's status) and signed in from `StandardSignIns`, comparing the kept
  launch with the current one. A kept answer for another launch reads as
  undetermined. `StandardSignIns` is an owner the cache follows, so a landed
  answer refreshes it.

## States

```mermaid
stateDiagram-v2
  [*] --> Unasked
  Unasked --> Probing: Re-check or status read
  Probing --> Owed: Re-check or status read
  Owed --> Probing: answer kept, owed probe starts
  Probing --> Kept: answer kept
  Kept --> Probing: Re-check, or status read while not signed in
```

| State | Setup shows |
| --- | --- |
| Unasked | not signed in (undetermined) |
| Probing, Owed | the kept answer, if any |
| Kept, signed in for the current launch | ready |
| Kept, signed out | needs sign-in |
| Kept, undetermined or for another launch | needs sign-in (undetermined) |

## Rules

- **ReadyMeansProbedSignedIn** (AGENT-038): an agent reads `ready` only after
  a probe of the launch the gateway would run now saw it signed in.
- **RecheckSettlesFresh**: once nothing runs or is owed, the kept answer
  reflects the person's sign-in at the newest ask, or later. An ask that
  arrives while a probe runs is not answered by that probe.
- **AtMostOneProbe**: a probe is owed only while one runs, so at most one runs
  per agent and one waits behind it, however often setup asks.
- **RouteNeverProbes**: the unauthenticated route never starts a probe.

## Not modeled

A sign-out after a signed-in answer is not seen until the next Re-check, or
until a turn is refused for sign-in, which the [sign-in
evidence](agent-sign-in-evidence.md) store keeps and readiness reports as
signed out. The model's `WorldChange` lets the kept answer go stale in the same
way; only freshness at an ask is promised.

The 30-second session deadline and the scratch folder are not modeled. The
rules are checked in code by the `spec_agent_038_*` tests in
`crates/nessa-gateway/tests/agents/standard_sign_ins.rs` and end to end by the
eval story `registry-standard-agent-sign-in` (mock quokka signed out through its
`session-new` switch, then signed in).
