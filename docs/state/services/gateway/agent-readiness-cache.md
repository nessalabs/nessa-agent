---
id: gateway-agent-readiness-cache
title: Answer setup's agent question without starting anything
kind: statechart
status: implemented
parent: gateway
summary: GET /onboarding/agents is unauthenticated, so it never asks the
  machine. It serves the last readiness answer the gateway kept, or waits for a
  probe already running. Probes start only when an owner of what the answer is
  made of changes (agent programs, sign-in evidence), on the gateway's own slow
  recheck while an agent is not ready and setup is open, and on the
  authenticated agents.runtimeStatus read, one at a time.
sources:
  - docs/state/tla/services/gateway/AgentReadinessCache.tla
  - crates/nessa-gateway-machines/src/agents/application/readiness_cache.rs
  - crates/nessa-gateway-machines/src/agents/application/sign_in_evidence.rs
  - crates/nessa-gateway/src/product/shown_agents.rs
  - crates/nessa-gateway/src/server/entrypoint/agents.rs
  - crates/nessa-gateway-machines/src/agent_programs/mod.rs
  - crates/nessa-gateway-machines/src/agent_programs/readings.rs
  - crates/nessa-server/src/composition/shown_agents.rs
  - crates/nessa-server/src/composition/local_auth.rs
  - src/onboarding/adapters/agents.ts
sourceRevision: "8646bb6611017bbb71d4323d4580996893c8ff90"
model:
  spec: tla/services/gateway/AgentReadinessCache.tla
  config: tla/services/gateway/AgentReadinessCache.cfg
  steps:
    Change: Something on the machine changes what a probe would say, such as the
      person signing in or installing an agent.
    Refresh: The gateway or an authenticated caller asks for a new reading. With no
      probe running one starts; with one running, another is owed after it.
    Read: The running probe reads the machine.
    Finish: The probe lands its answer in the cache, and starts the owed probe if
      there is one.
    FinishLost: The probe comes apart. The cache is emptied rather than left holding
      an answer older than a refresh asked for.
    RouteAsk: An unauthenticated caller asks GET /onboarding/agents.
    RouteAnswer: Once no probe runs or is owed, the route answers from the cache, or
      declines when it is empty.
    RouteDeadline: The route stops waiting and declines.
    RouteDone: The route's caller has its answer.
diagramLinks: {}
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T10:59:48.809Z
  config: tla/services/gateway/AgentReadinessCache.cfg
  modelDigest: 80317af892745fc8ab0730dcfef88a6670c8e1f12880f81373f4856f4a325625
  states: 979
  held:
    - TypeOK
    - RouteNeverProbes
    - RouteAnswersFresh
    - RefreshSettlesFresh
    - AtMostOneProbe
    - OwnerChangesFollowed
  broke: []
  unchecked: []
---
# Answer setup's agent question without starting anything

Setup asks the gateway which agents could start here before there is a
session, so `GET /onboarding/agents` answers without authentication. Asking
the machine means reading credential files and, on macOS, running `security`
and the agents' own status commands. Before this page the route started that
probe itself, so anything that could reach the port could make the gateway
start processes. The contract (agent runtimes C7, rule HOSTRT-009) is that the
route serves a kept answer and never starts a process.

## Who owns what

- **The readiness answer**: `AgentReadinessCache`, one per gateway. It is a
  second kept per-agent answer beside the `HostRuntimes` status, because the
  route's words include sign-in state, which the runtime status does not
  carry. It keeps the last probe's answer (or that the probe came apart),
  whether a probe is running, and whether another is owed after it. All three
  change under one lock, so an answer and the end of its run are seen together.
- **When a probe starts**: only `refresh`, called by
  - the gateway at start;
  - each change of an owner the answer is made of: `HostRuntimes`
    (a capture, a Re-check, a pin, a catalog publish) and the
    [sign-in evidence](agent-sign-in-evidence.md) store, which tells its
    followers only when it keeps a newer turn;
  - the gateway's own recheck while some agent is not `ready` or
    `not-configured` and the route was read in the last two minutes (setup is
    open), every 10 seconds doubling to once a minute, back to 10 seconds once
    everything is ready or setup closes. This is what notices a sign-in or
    install done in a terminal, which nothing in the gateway can see, for a
    setup page with no session (a browser on an SSH host). A read only marks
    setup open; whether and when to probe is the gateway's timer, so however
    many reads arrive the rate does not change, and with setup closed an agent
    that stays signed out or missing is never asked about again;
  - the authenticated `agents.runtimeStatus` read (Cedar `agents.read`), which
    the desktop's setup sends before reading the route so "Check again" right
    after signing in is current. However often it is called, at most one probe
    runs and one waits behind it, and a person who can read the gateway can
    already start agent processes by running turns.
- **Which agents**: every agent the current catalog snapshot lists, read when
  each probe starts, so a catalog agent appears once listed. A catalog agent's
  sign-in comes from [its own check](standard-agent-sign-in.md), which only
  authenticated callers start; this cache's probes only read what it kept.
- **The route**: reads what is kept. It has no way to call `refresh`, and it reaches the
  cache only through the gateway's port `ShownAgents`, whose `readings` says that nothing is
  kept yet or that the probe came apart instead of a reading. The route answers those with 503 and 500, because
  an invented readiness would send a person to install or sign in to an agent that is
  fine. An agent whose sign-in could not be told is shown as one that needs it.

## States

```mermaid
stateDiagram-v2
  [*] --> Probing: gateway start
  Idle --> Probing: refresh
  Probing --> Owed: refresh
  Owed --> Owed: refresh
  Probing --> Idle: answer lands, or the probe comes apart
  Owed --> Probing: answer lands, or the probe comes apart, and the owed probe starts
```

| State | Cache | Route |
| --- | --- | --- |
| Idle | the last answer, a lost probe, or empty | answers from the cache: 200, 500 after a lost probe, 503 when empty |
| Probing | the last answer, a lost probe, or empty | waits, up to its deadline, then 503 |
| Owed | the last answer, a lost probe, or empty | waits, up to its deadline, then 503 |

A probe that comes apart replaces what was kept, so the route never serves an
answer older than the refresh that was asked for; it says 500, the server
failing, rather than 503, a machine that would not answer in time.

## Rules

- **RouteNeverProbes**: no probe is ever started on the route's behalf.
- **RouteAnswersFresh**: an answer the route gives reflects the machine as it
  was at the newest refresh asked for before the route was asked, or later.
- **RefreshSettlesFresh**: once nothing runs or is owed, a kept answer
  reflects the machine at the newest refresh, or later. A refresh that arrives
  while a probe runs is not answered by that probe, which may have read the
  machine before the person signed in.
- **OwnerChangesFollowed**: once nothing runs or is owed, a kept answer
  reflects every change of an owner the gateway follows.
- **AtMostOneProbe**: a probe is owed only while one runs, so at most one runs
  and at most one waits behind it, however many callers ask.

A change nothing in the gateway sees (the `Change` step) is caught up by the
recheck within a minute while an agent is not ready and setup is open, or by
the next authenticated read.

The route waits at most five seconds. Refreshes arriving back to back can keep
it waiting that long, and it then declines with 503, which setup shows as no
answer with a retry.

## Not modeled

An owner's change reaches the cache through a watch channel and a task that
calls `refresh`, so for a moment after the change the cache is settled and
still holds the older answer. `OwnerChange` makes the two one step; a route
read in that moment is answered as if it came just before the change.

A probe that comes apart is modeled as an empty cache (`declined`); the code
answers 500 for it, not 503.

The recheck timer and the two-minute setup window are not modeled; they are
checked by `spec_hostrt_009_an_unsettled_answer_is_asked_again_by_the_gateway`
and `spec_hostrt_009_with_setup_closed_the_gateway_does_not_ask_again`.

The per-agent mapping of a probe to a readiness word is
[agent sign-in evidence](agent-sign-in-evidence.md) and the agent runtimes
pages. This page follows only when a probe runs and which answer is served.
