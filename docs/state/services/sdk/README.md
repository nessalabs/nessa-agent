---
id: "sdk"
title: "Agent SDK"
kind: "service"
status: "implemented"
summary: "The SDK manages one live agent owner per conversation."
parent: "nessa"
sources:
  - "crates/nessa-session-store/src/ownership.rs"
  - "crates/nessa-agent-domain/src/agent_execution/subagents/graph/settlement.rs"
  - "crates/nessa-agent-domain/src/agent_execution/subagents/values.rs"
  - "crates/nessa-agent-engine/src/agent_execution/subagents/coordinator.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/lifecycle.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/scheduling.rs"
  - "crates/nessa-agent-engine/src/agent_execution/sessions/manager.rs"
  - "crates/nessa-agent-domain/src/agent_execution/executions/entities/invocation_history.rs"
diagramLinks:
  Attachment: "sdk-attachment"
  Scheduling: "sdk-scheduling"
  Reviews: "sdk-reviews"
  Cleanup: "sdk-cleanup"
  History: "sdk-history"
  Runtime: "sdk-runtime"
---

# Agent SDK

The SDK manages one live agent owner per conversation. It opens the external agent, schedules inputs, handles waiting requests and saves history.

These concerns can be active together. Stopping work, releasing a process and saving the cleanup record are separate results, so each has its own page.

## Owner map

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Attachment[Provider attachment]
    Scheduling[Submission scheduling and recovery]
    Reviews[Permission reviews]
    Cleanup[Work admission and cleanup]
    History[Committed history and restoration]
    Runtime[Runtime and tools flows]
    Attachment -->|ready generation| Scheduling
    Scheduling -->|owning execution| Reviews
    Scheduling -->|retained facts| History
    Reviews -->|response failure| Cleanup
    Attachment -->|opening failure| Cleanup
    History -->|exact context restoration| Attachment
    Runtime --> Attachment
```

## Browse this area

- [Authoring and maintaining statecharts](../../authoring.md)
- [Provider attachment](attachment.md)
- [Work admission and provider cleanup](cleanup.md)
- [Committed history and restoration](history.md)
- [Permission choice and response delivery](reviews.md)
- [Runtime and tools](runtime/README.md)
- [Submission scheduling and recovery](scheduling.md)

Ownership snapshots use [bounded physical SQLite work](../storage/README.md#physical-adapter-work)
owned by each store instance. Snapshot revision authority remains with the
coordinator; this adapter lifetime is separate from submission scheduling.

Turn Stop is a separate [captured-turn command](runtime/stop-cancels-owned-work-and-confirms-process-cleanup.md#turn-cancellation-and-ownership). The ownership graph below describes SDK lifetime closure. The separate [product parent Stop](../desktop/chat/stop-active-and-queued-work.md#owned-descendants) now captures unfinished owned descendant turns by default without closing their lifetimes.

## Parent and child close settlement

The [ownership graph](../../../../crates/nessa-agent-domain/src/agent_execution/subagents/graph/settlement.rs)
owns exact resource observation debt, actual absence proof and first close scope.
Its [evidence values](../../../../crates/nessa-agent-domain/src/agent_execution/subagents/values.rs)
provide the shared exact acknowledgement transition.
The [coordinator](../../../../crates/nessa-agent-engine/src/agent_execution/subagents/coordinator.rs)
owns one drain generation and ordered snapshot writes. The ordering contract and
regression names live in [ADR329](../../../adr/todo/329-subagents.md#owned-settlement-and-supervision-625-646-649).

```mermaid
stateDiagram-v2
    Open --> Closing: first close seals admission
    Closing --> Closing: install actual resource or absence proof; retry exact audit debt
    Closing --> ClosingSafety: owned proof ready and independent child closes complete
    ClosingSafety --> Completion: covering Closing snapshot acknowledged
    Completion --> Closing: Completion audit fails; explicit retry
    Completion --> Closed: exact audit acknowledged for the whole owned group
    Closed --> Closed: final snapshot failure permits writer retry
    note right of Closed
        Restore checks structural refusal before ancestry-derived proof.
        Only accepted history repairs interrupted cascades.
        Acknowledged Completion requires the whole owned group Closed.
        Contradictory retained history is refused without repair.
    end note
```

Attachment callbacks install observed facts and notify the owned drain. Explicit
end and join calls wait for its result. The real-Agent factory regressions
`row_34_factory_gate_installs_on_real_agent_and_shared_close_refuses_attachment`
and `row_35_failed_factory_revokes_stale_real_agent_attachment_authority` enforce
this dependency through `LifetimeGate::note_attachment`.

```mermaid
flowchart LR
    Caller[Explicit end or join]
    Drain[Owned drain generation]
    Physical[Physical close future]
    Attachment[Agent attachment cleanup]
    Callback[Attachment report callback]
    Graph[First-owner facts and exact audit debt]
    Scope[Graph-derived first close owner]
    Caller -->|requested lifetime| Scope
    Scope -->|await selected generation| Drain
    Drain -->|await physical outcome| Physical
    Physical -->|await Agent close| Attachment
    Attachment -->|report observed cleanup| Callback
    Callback -.->|install observation| Graph
    Callback -.->|notify owner and return| Drain
    Drain -->|audit and persist settlement| Graph
```

Physical release returns capacity before auditing its exact observation. A Released
resource can therefore remain Closing while audit debt exists. Each independently
closing child keeps its own operation; the parent's drain joins that child's
Completion. A child already cascaded into an ancestor's close reads and retries
that ancestor's generation. Its external attachment choice applies only to the
requested target. The [first-owner regressions](../../../../crates/nessa-agent-engine/tests/application/agent_execution/subagents/settlement.rs)
exercise both arrival orders and preserve the ancestor's physical cleanup. An acknowledged Closing proof lets resume recover a rejected final
Closed write without inferring ownership from empty memory.

The [public lifecycle regressions](../../../../crates/nessa-agent-engine/tests/application/agent_execution/subagents.rs)
exercise startup rejection, selective coordinator audit rejection and terminal
store recovery. The [SQLite cases](../../../../crates/nessa-session-store/src/ownership/tests/settlement.rs)
exercise real reopen and reject contradictory or proofless settlement bodies.

The [retained-history regressions](../../../../crates/nessa-agent-domain/tests/domain/agent_execution/ownership/settlement_relationships.rs)
check cyclic ancestry returns its first structural refusal and acknowledged
Completion cannot authorize a partly Closed group. Independent close owners
remain separate. The [public SQLite refusal case](../../../../crates/nessa-session-store/tests/session_storage/ownership_settlement.rs)
checks the same group correlation without rewriting the stored body or schema.

Decoded refused SQLite history stays inspectable through a sealed coordinator;
resume preserves its original rows and performs no audit or recovery writes.
Malformed wire shapes remain decoder errors. These boundaries share the
[canonical restore ordering](../../../adr/todo/329-subagents.md#owned-settlement-and-supervision-625-646-649).

## Model coverage

Component index. This page groups independent owners; its component arrows are not a lifecycle or a model proof. Open the feature pages for exact checked scope and exclusions.

- [Parent and child agent ownership](ownership.md)

- [Child preparation](child-preparation.md)
- [History preparation and restoration](history-restoration.md)
- [Permission rules and review notices](permission-rules.md)
- [Nessa's own calls that do not ask](own-calls-that-do-not-ask.md)
- [What a saved permission covers](what-a-saved-permission-covers.md)

- [History erasure and incarnation recovery](history-erasure.md)

- [Native context admission and opening](context-admission.md)
- [Retained context validation](context-validation.md)
- [Unfinished turn recovery](stop-recovery.md)
- [Messages sent into a running turn, and Stop](mid-turn-input.md)
- [Messages sent into a running Codex turn](mid-turn-input-codex.md)

Built on it: [a server that keeps agents, outside our workspace](outside-server.md).

Proposed for the [agent API others embed](../../../../design/features/agents/agent-api.md):

- [Start an agent and let its handles go](agent-start-and-drop.md)
- [Use and close a started agent](agent-handles.md)
- [Send one message and know what became of it](agent-send.md)
- [Read what a turn does](turn-events.md)
- [Stop one turn, wherever it is](turn-stop.md)
- [One message through every run of its turn](turn-goes-on.md)
