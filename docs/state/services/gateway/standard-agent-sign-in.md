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
  the launch the gateway would run now. An applied Re-check starts a probe; an
  authenticated status read starts one only when nothing is kept for the current
  launch. One runs at a time per agent.
sources:
  - docs/state/tla/services/gateway/StandardSignInProbe.tla
  - crates/nessa-gateway-machines/src/agents/application/standard_sign_ins.rs
  - crates/nessa-gateway-machines/src/agents/application/readiness_cache.rs
  - crates/nessa-gateway-machines/src/agents/application/runtime_commands.rs
  - crates/nessa-gateway-machines/src/agent_programs/mod.rs
  - crates/nessa-server/src/composition/current_agent.rs
  - crates/nessa-server/src/composition/local_auth.rs
  - verification/eval/turns/stories/registry-standard-agent-sign-in.ts
sourceRevision: "8646bb6611017bbb71d4323d4580996893c8ff90"
model:
  spec: tla/services/gateway/StandardSignInProbe.tla
  config: tla/services/gateway/StandardSignInProbe.cfg
  steps:
    Recheck: An applied Re-check asks about the agent. With no probe running one
      starts; with one running, another is owed after it.
    StatusRead: An authenticated status read starts a probe only when none runs and
      nothing is kept for the current launch.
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
  sourceRevision: "d01ee9b77dec6c6420331e8db5e473d0e0bc5cac"
  checker: tlc-1.7.4
  date: 2026-12-11T20:39:29.508Z
  config: tla/services/gateway/StandardSignInProbe.cfg
  modelDigest: 9d0e13672bf30ebbc812a7952aaa0e422f0fda642f211db4fed4e56ba3f03a83
  states: 795
  held:
    - TypeOK
    - ReadyMeansProbedSignedIn
    - RecheckSettlesFresh
    - AtMostOneProbe
    - RouteNeverProbes
    - ReadsAskOncePerLaunch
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
  ran under, whether a probe is running, and whether another is owed after it.
  All of it changes under one lock. The launch is taken when a check starts,
  once the login-shell capture and the agent's program have settled: the
  catalog's launch digest, the program `HostRuntimes` resolved, and the
  capture generation (a Re-check captures again, so it is a new launch). A
  catalog publish that leaves the entry alone is the same launch. The launch
  identity stays `HostRuntimes`' and the capture's; the answer only names it.
  A check that comes apart (a panic) keeps `undetermined` for the launch it was
  checking and frees the slot.
- **The probe**: composition composes the agent exactly as a chat would (the same
  catalog admission, host program, environment and account gate), in a new
  empty scratch folder with no MCP servers, and opens it only if the launch is
  still the one the check started for (else undetermined), bounded by the
  SDK's own startup deadlines; spawn admission refuses a program or capture
  that moved after that. A session is dropped at once, which the SDK closes as
  `SessionHandlesDropped`; a refused open's retained cleanup is retried until
  confirmed (three tries, then logged). A session means signed in,
  `AuthenticationRequired` (ACP `-32000`) means signed out, and anything else
  (refused, timed out, the agent failed) is undetermined. Each check gets its
  own numbered folder under `sign-in-checks/<agent>/`; the next check removes
  all but the previous one, so a folder is not removed while the process that
  ran in it may still be exiting.
- **When a probe starts**: on an applied Re-check, told by `RecheckCommands`
  (the owner of "applied": a replayed request id or a rate-limited one starts
  nothing), and on an authenticated `agents.runtimeStatus` read only when no
  probe runs and nothing is kept for the current launch, so reads start at
  most one probe per launch. Never from `GET /onboarding/agents` or the
  readiness cache's own timers: opening a session starts the agent, and the
  route is unauthenticated (C7).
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
  Kept --> Probing: Re-check, or status read once the launch changed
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
- **ReadsAskOncePerLaunch**: status reads start at most one probe for each
  launch; asking again is a Re-check, an admin command that is rate limited.

## Not modeled

A sign-out after a signed-in answer is not seen until the next Re-check, or
until a turn is refused for sign-in, which the [sign-in
evidence](agent-sign-in-evidence.md) store keeps and readiness reports as
signed out. For that store a catalog agent's sign-in version is the count of
checks started, so a refusal holds until a check started after it; a check
already running when the turn was refused does not release it. The model's
`WorldChange` lets the kept answer go stale in the same
way; only freshness at an ask is promised.

The SDK's startup deadlines, the cleanup retries and the scratch folders are
not modeled. A check that finds no settled launch (the capture or the program
did not settle in time, or the program is gone) keeps undetermined for no
launch and starts no agent process, so a later status read may ask again; the
model's `LandUndetermined` always names the launch. The
rules are checked in code by the `spec_agent_038_*` tests in
`crates/nessa-gateway-machines/tests/agents/standard_sign_ins.rs` and end to end by the
eval story `registry-standard-agent-sign-in` (mock quokka signed in, then
signed out through its `session-new` switch; the wire says
`needs-authentication` both for signed out and for not known, so the story
shows "no longer ready"). The mapping from an open's
result to an answer is
`spec_agent_038_only_an_opened_session_is_signed_in_and_only_authentication_required_signed_out`
in `crates/nessa-server/tests/composition/current_agent.rs`.
