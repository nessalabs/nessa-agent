---
id: sdk-cleanup-proof
title: Record a close's cleanup proof against the attachment it retired
kind: statechart
status: implemented
parent: sdk
summary: A close names the attachment and provider generations it retires, and
  records its cleanup proof only while both still hold. Its own retirement of
  the attachment it closed must not count as a newer one.
sources:
  - crates/nessa-agent-engine/src/agent_execution/agents/lifecycle.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/scheduling.rs
  - crates/nessa-agent-engine/tests/application/agent_execution/agents/coordination/confirmed_cleanup.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/ending/close.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/CleanupProof.tla
  config: tla/services/sdk/CleanupProof.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T04:11:14.573Z
  config: tla/services/sdk/CleanupProof.cfg
  modelDigest: a6071fb043811725ad7e45c70e81ece4fec3bb50d3cfcbbacffbcb085e0096b0
  states: 32
  held:
    - TypeOK
    - StaleOnlyWhenSuperseded
    - RecordedOnlyWhenCurrent
    - OwnRetirementFollowsTicket
  broke: []
  unchecked: []
---
# Record a close's cleanup proof against the attachment it retired

When an agent stops by itself, the provider fails first and the lifecycle
fences admission (`Blocked`, cleanup not started) while the attachment is
still the live one. The gateway then closes the agent so the next message
opens it again (`reopen_ended` → `close_scheduled_report`). That close joins
the fence, starts the cleanup attempt, finalizes it, and records the cleanup
proof (`record_cleanup_proof`) under the resource fence. The proof is refused
as stale when the attachment or provider generation moved after the close's
ticket was made: a replacement attachment started, or a newer close owes
its own evidence.

## Who owns what

| Fact | Owner | Rule |
| --- | --- | --- |
| Retiring the attachment a stop closes | a fresh stop at its start (`start_stop_locked`); a stop that joins a self-stop's fence at its confirmed finalization (`retire_confirmed_provider_generation`) | a joined stop keeps the attachment live until cleanup is confirmed, so a failed cleanup still reads as held |
| The generation that retirement made | the lifecycle's `stop_retirement`, keyed by the stop's id | written by the retirement itself, under the state lock |
| The generations a proof is fenced on | the close's ticket (`CloseAttempt`) | the provider generation it named, and the attachment generation it named or the one its own stop's retirement made |
| A replacement attachment | `start_attachment` | moves the provider generation |
| A newer close, or an abandoned authorization | a fresh `start_stop_locked`, `abandon_attachment_authorization` | moves the attachment generation past the recorded retirement |

Before this page, the proof compared only the generations its ticket named.
A stop that joined a self-stop fence named the live attachment's generation,
and its own confirmed finalization then retired that attachment and moved
the generation. The proof was refused `AttachmentAuthorizationStale`, the
gateway kept the conversation's slot stopping, and sends were refused
`conversation_closed` until the 10 s resume retry (nessa-agent#1720).

```mermaid
stateDiagram-v2
    [*] --> Open
    Open --> Fenced: provider fails by itself / fence admission, attachment still live
    Open --> Stopping: start_stop_locked / retire attachment, ticket names the new generation
    Fenced --> Stopping: start_stop_locked joins the fence / ticket names the live generation
    Stopping --> Finalized: confirmed / retire a still-live attachment, record its generation as this stop's
    Finalized --> Open: confirmed and audited / reopen
    Finalized --> Recorded: record_cleanup_proof [provider generation and attachment generation are the ticket's or its own retirement's]
    Finalized --> Stale: record_cleanup_proof [a replacement or newer close moved them]
    Open --> Open: start_attachment / replacement moves provider generation
```

## Bounded rule model

[CleanupProof.tla](../../tla/services/sdk/CleanupProof.tla) follows one close
of a live agent, fresh or joining a self-stop fence, with at most one
replacement attachment and one newer close after it reopens. The proof may
be recorded before or after the reopen, the replacement and the newer close.

- `StaleOnlyWhenSuperseded`: a proof is refused only when a replacement or
  a newer close happened first.
- `RecordedOnlyWhenCurrent`: a proof is never recorded over a replacement or a
  newer close.
- `OwnRetirementFollowsTicket`: the retirement recorded as the close's own is
  the one step after the generation its ticket named.

Negative controls live in
[cleanup-proof.mjs](../../../../scripts/state-docs/probes/cleanup-proof.mjs).
A proof that does not know its close's own retirement (the #1720 bug) breaks
`StaleOnlyWhenSuperseded` on the self-stop, join, finalize, proof path. Taking
any recorded retirement as current, or fencing on one generation only, breaks
`RecordedOnlyWhenCurrent` through a newer close or a replacement.

The model abstracts away work permits, waiting inputs, audit failures,
unconfirmed cleanup retries, attachment authorization and abandonment, and
the gateway slot. It makes no liveness claim. Physical cleanup ordering is
owned by [Work admission and provider cleanup](cleanup.md); the opening
attempt by [Provider attachment](attachment.md).

The Rust regression
`a_close_joining_a_self_stop_records_its_own_cleanup_proof` fails without the
fix with `AttachmentAuthorizationStale`, and then checks that a replacement
still makes the same proof stale. The conversation stress step `withdraw`
withdraws a review the agent waits on and then sends twice in the window; the
scripted agent cannot make an agent stop itself on demand, so the end-to-end
proof of the fix is the chaos seed that reproduced it
(`conversation-chaos.mjs --seed 57524599`).

Run the catalog and models with the [state verification commands](../../../../scripts/state-docs/README.md). A TLC result checks this design abstraction, not the implementation.
