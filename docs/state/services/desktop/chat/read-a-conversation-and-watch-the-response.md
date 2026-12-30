---
id: "desktop-chat-read-a-conversation-and-watch-the-response"
title: "read a conversation and watch the response"
kind: "flow"
status: "mixed"
summary: "The panel follows the conversation on screen: the gateway sends its view when it changes."
parent: "desktop-chat"
sources:
  - "src/conversation/ui/use-conversation.ts"
  - "src/conversation/adapters/gateway/effects.ts"
  - "src/conversation/adapters/store/slice.ts"
  - "src/conversation/application/usecases/apply-view.ts"
  - "crates/nessa-conversation/src/application/service.rs"
  - "crates/nessa-conversation/src/application/service/reading/views.rs"
  - "crates/nessa-projection/src/projection.rs"
  - "crates/nessa-session-view/src/view.rs"
  - "crates/nessa-gateway/src/product/conversation.rs"
  - "crates/nessa-gateway-sessions/src/reading/handlers.rs"
  - "crates/nessa-gateway-sessions/src/following/view.rs"
  - "src/conversation/adapters/agent-stream/transcript.ts"
  - "src/conversation/ui/transcript.tsx"
  - "src/conversation/ui/conversation-controls.tsx"
  - "src/conversation/adapters/store/slice.test.ts"
  - "src/conversation/adapters/gateway/effects.test.ts"
  - "src/conversation/application/usecases/apply-view-terminal.test.ts"
  - "src/conversation/adapters/agent-stream/transcript.test.ts"
  - "crates/nessa-conversation/tests/conversation/projection.rs"
diagramLinks: {}
---

# read a conversation and watch the response

The tab on screen follows its conversation (`sessions.followView`): the gateway sends the current view when the follow opens and again whenever what it shows changes. The panel replaces its previous view with each one, so text, work and approval requests stay together. Nothing is asked on a timer. A waiting request is drawn on top of the message box: [answer a permission question in the panel](answer-a-permission-question-in-the-panel.md).

This view is a limited window into the conversation, not a complete history download. The panel reads committed output. The SDK can emit text before saving it; a crash can lose that text before the panel sees it. Switching or closing a tab ends that view's follow; it does not by itself stop the agent.

After a command (send, control, stop), the tab is followed again, so the view it shows is read after the command was answered; a tab that is not on screen is read once instead. A view from the follow it replaced is dropped.

```mermaid
stateDiagram-v2
    state "Not followed" as Stopped
    state "Following the tab on screen" as Following {
        [*] --> Opening
        state "Live: apply each view" as Live
        state "Wait to try again" as Waiting
        Opening --> Live: First view / apply it, clear the read error
        Opening --> Waiting: Refused / keep the view, show the read error
        Live --> Live: View changed / apply it
        Live --> Live: Cut, or ended for now / the client follows on by itself
        Live --> Waiting: Refused / show the read error
        Waiting --> Opening: After 2000 ms
    }
    [*] --> Stopped
    Stopped --> Following: Active conversation ready and transport available
    Following --> Following: Command answered / follow again
    Following --> Stopped: Switch tab, unmount, transport unavailable, or deleted
    note right of Waiting
        A deleted conversation is not tried again.
        Views replace the transcript; they are not replay events.
    end note
```

## Further reading

[Source](../../../../../src/conversation/ui/use-conversation.ts) · [Related source](../../../../../src/conversation/adapters/gateway/effects.ts) · [Related tests](../../../../../src/conversation/adapters/gateway/effects.test.ts) · [Design](../../../../design/record-subscriptions.md)

## Model coverage

Disposition: shared owner model. Read replacement and connection lifetime are shared backend/client owners. [sdk-history](../../sdk/history.md) [client-connection](../../client/connection.md)

The desktop [transcript window owner](../workspace/transcript-scroll.md) separately models which turns are drawn, the reader's place as rows change above it, and following the end. It does not apply the desktop scroll guarantee to the floating panel. Transcript rendering, animation and projection-to-UI correctness remain outside those models.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.
