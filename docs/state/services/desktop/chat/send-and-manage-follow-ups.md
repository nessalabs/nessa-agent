---
id: "desktop-chat-send-and-manage-follow-ups"
title: "send and manage follow-ups"
kind: "flow"
status: "mixed"
summary: "A follow-up joins the running answer, or waits behind messages already queued."
parent: "desktop-chat"
sources:
  - "src/conversation/ui/use-conversation.ts"
  - "src/panel/ui/app.tsx"
  - "src/conversation/model/joins-answer.ts"
  - "src/conversation/model/said-waiting.ts"
  - "src/conversation/ui/conversation-queue.tsx"
  - "src/conversation/adapters/store/slice.ts"
  - "crates/nessa-conversation/src/application/service.rs"
  - "crates/nessa-conversation/src/application/service/sending/submit.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/scheduling.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/coordination.rs"
  - "crates/nessa-agent-ports/src/agent_execution/providers/steering.rs"
  - "crates/nessa-sdk/docs/agent_execution/scheduling.md"
  - "src/conversation/adapters/store/reorder.test.ts"
  - "crates/nessa-conversation/tests/conversation/reorder.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/agents/conformance/queue_order.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/agents/scheduling.rs"
  - "crates/nessa-conversation/tests/conversation/application.rs"
diagramLinks: {}
---

# send and manage follow-ups

A follow-up joins the running answer when the agent takes messages mid-turn and nothing else waits. Otherwise it waits behind the current message. Nobody chooses between the two: `joinsRunningAnswer` in `src/conversation/model/joins-answer.ts` decides it for the panel and the main window. Nessa's own notes to the agent, such as the result of a background task, wait in the same queue but reach the windows with nothing in them. `isSaid` in `src/conversation/model/said-waiting.ts` leaves them out: they are not drawn and do not hold back the next message. Nessa can keep up to 64 waiting inputs. You can withdraw or reorder waiting inputs before they start.

Steer changes how a follow-up is delivered. Boundary steering waits for a suitable execution boundary; it does not interrupt the active message. Native steering uses the agent's supported input channel. If delivery is uncertain, Nessa does not resend it as an ordinary message. Queue controls can finish while the agent is still starting.

```mermaid
stateDiagram-v2
    state "New follow-up" as Input
    state "Ordinary FIFO queue" as Queued
    state "Priority boundary queue" as Priority
    state "Await native steering answer" as Steering
    state "Injected into active invocation" as Injected
    state "Retained steering failure" as Failed
    [*] --> Input
    Input --> Queued: Others wait or no steering / admit input
    Input --> Priority: Steer [native steering unavailable]
    Input --> Steering: Steer [native steering supported]
    Steering --> Injected: Injection acknowledged / retain target and offset
    Steering --> Priority: Explicitly unconsumed or no active target
    Steering --> Failed: Ambiguous acknowledgement / stop waiting work
    Queued --> Queued: Reorder or promote / refresh current queue
    Priority --> Priority: Reorder or promote / preserve priority partition
    Queued --> Withdrawn: Remove [still pending under scheduler lock]
    Priority --> Withdrawn: Remove [still pending under scheduler lock]
    Queued --> Dispatched: Scheduler selects input
    Priority --> Dispatched: Next invocation boundary
    Injected --> [*]
    Dispatched --> [*]
    Withdrawn --> [*]
    Failed --> [*]
    note right of Queued
        Controls refresh the authoritative view after failure too.
        NotPending does not prove work was undone.
        Reorder needs the complete waiting-ID set.
    end note
```

## Further reading

[Source](../../../../../src/conversation/ui/use-conversation.ts) · [Related source](../../../../../src/panel/ui/app.tsx) · [Related tests](../../../../../src/conversation/adapters/store/reorder.test.ts)

## Model coverage

Disposition: shared owner model. Scheduling owns queued work; local recovery owns stable retry identity. [sdk-scheduling](../../sdk/scheduling.md) [desktop-chat-recover-a-refused-or-unconfirmed-send](recover-a-refused-or-unconfirmed-send.md)

Excluded: Queue drag/reorder UI, steering presentation and cross-layer command integration remain unmodeled.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.
