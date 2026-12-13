---
id: sdk-start-fresh
title: Start fresh when an agent will not reopen a chat
kind: statechart
status: implemented
summary: "Opening a used chat asks the agent to resume its saved session. An
  agent that refuses leaves the attachment failed with context_not_restored; a
  send is then refused before it is accepted, and only the person's Start fresh,
  admitted from that failure, opens a new native session of the same agent,
  saved together with its restart record. The first turn after it is given the
  chat's earlier turns."
parent: sdk
sources:
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/handoffs.rs
  - crates/nessa-conversation/src/application/service/handoffs.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/StartFresh.tla
  config: tla/services/sdk/StartFresh.cfg
  steps:
    Init: A used chat attached to its saved native session 0.
    Close: The agent stops (parked); the chat keeps its session.
    GatewayRestart: The gateway restarts; the attachment failure and any seed are forgotten.
    Reopen: An opening of the absent chat (a read or a send); it takes a waiting
      Start fresh seed, or asks the agent to resume the saved session.
    ResumeOk: The agent resumed the saved session.
    ResumeRefused: The agent answered session/resume with an error, or offers no
      resume; the attachment fails with context_not_restored.
    ResumeBroken: The transport broke or the start deadline passed during resume;
      another failure, not a refusal.
    Send: A message; refused before it is accepted while the failure is
      context_not_restored.
    StartFresh: The person's Start fresh with a request id, admitted only from
      context_not_restored; it leaves its seed before stopping the agent.
    StopDone: The failed agent is stopped; the chat is absent.
    SeedLate: Only in the SeedBeforeStop control, the seed left after the stop.
    Resolve: Start fresh opens the chat if nothing else did, and takes back a seed
      no opening took.
    RepeatStartFresh: The same request again answers as the first did.
    FreshOpened: The new native session opens and its restart record is saved with
      its id in the same save.
    FreshSaved: Only in the SaveTogether control, the record saved after the session.
    FreshFailed: The fresh opening failed; nothing was recorded.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-12T20:20:17.140Z
  config: tla/services/sdk/StartFresh.cfg
  modelDigest: c675ac59a126537e98e52834f00c8a8a6b9b98d122a56372c9d344e01f3ad52d
  states: 130
  held:
    - TypeOK
    - NoSilentReset
    - RestartWithItsSession
    - NoTurnIntoRefusal
    - FreshOnlyFromRefusalHolds
    - OneAdmissionPerRequest
    - NoLostStartFresh
  broke: []
  unchecked: []
---
A chat that has run turns reopens on the agent's own saved session. When the
agent refuses that, Nessa does not throw the session away by itself
(restoration invariant 4). It tells the person and offers Start fresh, which
goes on in a new session of the same agent given the chat's earlier turns, as
a switch of agent does (FRESH-001..003).

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Attached
    Attached --> Absent: agent stops
    Absent --> Restoring: send or Retry / session/resume
    Restoring --> Attached: resumed
    Restoring --> Refused: agent refused, or offers no resume
    Restoring --> Failed: transport broke, deadline
    Failed --> Restoring: send
    Refused --> Refused: send / refused, draft kept
    Refused --> Absent: gateway restart (failure forgotten)
    Refused --> Fresh: Start fresh (person) / seed, stop, open
    Fresh --> Attached: new session + restart record, one save
    Fresh --> Failed: opening failed, nothing recorded
    class Attached done
    class Refused refused
~~~

| Rule | Invariant |
| --- | --- |
| FRESH-001 A refusal never opens a new session by itself | `NoSilentReset` |
| FRESH-002 No message is accepted while the failure is context_not_restored | `NoTurnIntoRefusal` |
| FRESH-003 Start fresh is admitted only from context_not_restored | `FreshOnlyFromRefusalHolds` |
| FRESH-003 The restart record and its new session are one save | `RestartWithItsSession` |
| FRESH-003 One request admits once | `OneAdmissionPerRequest` |
| FRESH-003 An admitted Start fresh is carried out by whichever opening follows its stop | `NoLostStartFresh` |

Negative controls: accepting a send after a refusal (`RefuseSendOnRefusal`
off) breaks `NoTurnIntoRefusal`; admitting Start fresh from any phase
(`FreshOnlyFromRefusal` off) breaks `FreshOnlyFromRefusalHolds`; saving the
record after the session (`SaveTogether` off) breaks `RestartWithItsSession`;
opening fresh on a refusal by itself (`NoAutoFresh` off) breaks
`NoSilentReset`; leaving the seed after the stop (`SeedBeforeStop` off) lets
a window's read open the chat in between and breaks `NoLostStartFresh`.
