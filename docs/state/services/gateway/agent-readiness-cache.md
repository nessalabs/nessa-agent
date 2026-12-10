---
id: gateway-agent-readiness-cache
title: Answer setup's agent question without starting anything
kind: statechart
status: implemented
parent: gateway
summary: GET /onboarding/agents is unauthenticated, so it never asks the
  machine. It serves the last readiness answer the gateway kept, or waits for a
  probe already running. Only the gateway itself (at start and when its agent
  programs change) and authenticated callers start a probe, one at a time, and a
  request that arrives while one runs gets a fresh one after it.
sources:
  - docs/state/tla/services/gateway/AgentReadinessCache.tla
  - crates/nessa-gateway/src/agents/application/readiness_cache.rs
  - crates/nessa-gateway/src/agents/entrypoint/http.rs
  - crates/nessa-gateway/src/product/agent_runtime.rs
  - crates/nessa-server/src/composition/local_auth.rs
  - src/onboarding/adapters/agents.ts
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
  date: 2026-12-10T10:48:04.135Z
  config: tla/services/gateway/AgentReadinessCache.cfg
  modelDigest: 22e2d53fc658a352b4742fea06db77349d059975935f00e44f061a2df55b3097
  states: 514
  held:
    - TypeOK
    - RouteNeverProbes
    - RouteAnswersFresh
    - RefreshSettlesFresh
    - AtMostOneProbe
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

- **The readiness answer**: `AgentReadinessCache`, one per gateway. It keeps the
  last answer a probe produced, whether a probe is running, and whether another
  is owed after it. All three change under one lock, so a probe's answer and
  the end of its run are seen together.
- **When a probe starts**: only `refresh`. Its callers are the gateway at start
  and whenever `HostRuntimes` reports a change (a capture landing, a Re-check,
  a pin), and the authenticated `agents.runtimeStatus` read. The route has no
  way to call it.
- **What setup shows**: the route's answer. The desktop and web setup ask
  `agents.runtimeStatus` over their session first, when they have one, so the
  route's answer is one read after they asked.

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
| Idle | the last answer, or empty | answers from the cache, or 503 when empty |
| Probing | the last answer, or empty | waits, up to its deadline |
| Owed | the last answer, or empty | waits, up to its deadline |

A probe that comes apart empties the cache. The route then says 503 ("no
answer") rather than an answer older than the refresh that was asked for.

## Rules

- **RouteNeverProbes**: no probe is ever started on the route's behalf.
- **RouteAnswersFresh**: an answer the route gives reflects the machine as it
  was at the newest refresh asked for before the route was asked, or later.
- **RefreshSettlesFresh**: once nothing runs or is owed, a kept answer
  reflects the machine at the newest refresh, or later. A refresh that arrives
  while a probe runs is not answered by that probe, which may have read the
  machine before the person signed in.
- **AtMostOneProbe**: a probe is owed only while one runs, so at most one runs
  and at most one waits behind it, however many callers ask.

The route waits at most five seconds. A refresh arriving every few seconds can
keep it waiting that long, and it then declines with 503, which setup shows as
no answer with a retry.

## Not modeled

The per-agent mapping of a probe to a readiness word is
[agent sign-in evidence](agent-sign-in-evidence.md) and the agent runtimes
pages. This page follows only when a probe runs and which answer is served.
