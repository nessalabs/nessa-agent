---
id: "sdk-runtime-an-app-sends-a-message-and-gives-the-model-context"
title: "an app sends a message and gives the model context"
kind: "operation"
status: "implemented"
summary: "An app can send a message into its conversation as the person, after the person allows it, and can hold context for the model's next idle message."
parent: "sdk-runtime"
sourceRevision: "5ae45faa95fd88ae96c5f213e0e3fcd811284a91"
sources:
  - "crates/nessa-gateway-work/src/mcp_apps/mod.rs"
  - "crates/nessa-conversation/src/application/service/tools/app_calls.rs"
  - "crates/nessa-conversation/src/application/app_reviews.rs"
  - "crates/nessa-conversation/src/application/service.rs"
  - "crates/nessa-conversation/src/application/service/sending/submit.rs"
  - "crates/nessa-conversation-stores/src/infrastructure/context_drops.rs"
  - "crates/nessa-agent-domain/src/agent_execution/prompts/value_objects/app_message.rs"
  - "packages/nessa-client/src/application/client-files.ts"
  - "packages/nessa-client/src/protocol/mcp-app-validate.ts"
  - "docs/design/mcp-app-calls.md"
  - "crates/nessa-conversation/tests/conversation/app_messages.rs"
  - "crates/nessa-conversation-stores/tests/conversation/context_drops.rs"
  - "crates/nessa-gateway/tests/mcp_servers/gateway.rs"
  - "packages/nessa-client/src/protocol/mcp-app-validate.test.ts"
  - "src/desktop/widgets/app/adapters/gateway/app-messages.ts"
  - "src/desktop/widgets/app/application/bridge.ts"
  - "src/desktop/dependencies.ts"
  - "src/desktop/workspace/ui/transcript/approval-request.tsx"
  - "src/desktop/widgets/app/adapters/gateway/app-messages.test.ts"
  - "verification/eval/desktop/stories/mcp-app-review.ts"
diagramLinks: {}
---

# an app sends a message and gives the model context

An app can send a message into its conversation with `mcpApps.sendMessage`. The message is the person's turn, written by the app, and the saved invocation names the app. Every message waits for the person to allow it in its own app review. The one exception is a retry of a turn the agent already has. While a turn runs or input waits, the message is refused with `turn_running`. Its text is held to the same bound as the person's own message.

An app can also give the model context with `mcpApps.setModelContext`. The gateway holds one context per mount, and at most four mounts. Each context's text and structured content are each at most 8 KiB, past which the update is `invalid_request`, and together at most `AppModelContext::MAX_BYTES` (8 KiB), past which it is `mcp_request_too_large`. One update per conversation runs at a time, and each is recorded before it is held. The next person or app message admitted while nothing runs or waits takes every held context and carries them as one leading text block. A queued or steered message takes none.

The gateway answers both methods as described here. The product client sends them as `client.plugins.sendMcpAppMessage` and `client.plugins.setMcpAppModelContext`. The desktop window asks `mcpAppRequestProblem` first and sends nothing outside the schema's bounds; the gateway refuses such a request from any other caller.

The desktop window sends them for an app's `ui/message` and `ui/update-model-context`. It joins the app's text blocks into one text, and an update with no text and no structured content clears the mount's context. One mount's updates go one at a time, in the order the app gave them; one the app was already answered for, a timeout among those, or whose mount was released, is never sent. When the client cannot say the gateway did not take a request, the app is told it failed, not refused, so it does not send again a message the agent may have. While a message waits on its review, the window reads the conversation each round, so the person sees the card. The card says the app wants to send a message as you, because the review's `ask` is `message`. Once allowed, the message shows labelled with the app that wrote it. When the app's view ends, its mount is released, which withdraws a message still in review and drops its context.

Internal background-task completion is separate from an app message. It supplies
the task outcome to the model and leaves held app context for the next person or
app message. This checkpoint reviews that consumption boundary; the app review,
mount lifetime and desktop bridge retain their existing behavior.

## Held context

A held context is sent at most once. It is dropped unsent when its mount is released, when the conversation's opening ends, or when the conversation is deleted. A drop is recorded as `released` or `conversation_ended`, by whoever caused it. A context taken by a message that is then refused, or that fails before the agent is asked, is recorded as `not_sent`, and the app may give it again. A context carried by a turn that later fails is not given back. The turn's own record says what became of it.

```mermaid
stateDiagram-v2
    [*] --> Held: Update recorded / hold, replacing the mount's last
    Held --> Held: Another update / replace
    Held --> Cleared: Update with no context / let go unsent
    Held --> Taken: Person or app message admitted while idle / take under the submission lock
    Held --> Dropped: Mount released, opening ended or conversation deleted / record drop
    Taken --> Carried: Agent asked to take the message
    Taken --> Dropped: Message refused or failed before the agent / record not_sent
    Carried --> [*]
    Cleared --> [*]
    Dropped --> [*]
    note right of Carried
        A turn that then fails does not give the context back.
    end note
```

## Further reading

[Design](../../../../design/mcp-app-calls.md) · [Source](../../../../../crates/nessa-conversation/src/application/service/tools/app_calls.rs) · [Related tests](../../../../../crates/nessa-conversation/tests/conversation/app_messages.rs) · [Desktop adapter](../../../../../src/desktop/widgets/app/adapters/gateway/app-messages.ts)

## Model coverage

Shared owner model: [sdk-scheduling](../scheduling.md). Immutable submitted input and save-before-dispatch admission.

Context serialization, rich blocks and provider token accounting are boundary contracts. This relationship applies only to the stated scope, not every step of this journey. This scoped mapping retains earlier source checkpoints and is not executed implementation-test evidence.
