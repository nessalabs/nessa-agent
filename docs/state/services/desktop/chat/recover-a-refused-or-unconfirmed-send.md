---
id: "desktop-chat-recover-a-refused-or-unconfirmed-send"
title: "recover a refused or unconfirmed send"
kind: "flow"
status: "mixed"
summary: "A known refusal means the send was not accepted."
parent: "desktop-chat"
sources:
  - "src/conversation/adapters/store/slice.ts"
  - "src/conversation/application/usecases/send-draft.ts"
  - "src/conversation/ui/notification.ts"
  - "src/conversation/adapters/gateway/effects.ts"
  - "packages/nessa-client/src/application/client-chat.ts"
  - "packages/nessa-client/src/application/requests-in-doubt.ts"
  - "crates/nessa-conversation/src/application/service.rs"
  - "crates/nessa-conversation/src/application/service/sending/submit.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/submissions.rs"
  - "crates/nessa-sdk/docs/agent_execution/scheduling.md"
  - "src/conversation/adapters/store/unsent.test.ts"
  - "src/conversation/ui/notification.test.ts"
  - "src/conversation/adapters/gateway/effects.test.ts"
  - "packages/nessa-client/src/application/client-chat.test.ts"
  - "crates/nessa-agent-engine/tests/application/agent_execution/scheduling/retries.rs"
diagramLinks: {}
model:
  spec: tla/services/desktop/chat/recover-a-refused-or-unconfirmed-send.tla
  config: tla/services/desktop/chat/recover-a-refused-or-unconfirmed-send.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-03T03:27:47.081Z
  config: tla/services/desktop/chat/recover-a-refused-or-unconfirmed-send.cfg
  modelDigest: e72ae74dd66cdeb6325b828b767231be4953408075f58d36c0e2eea1f5e4aeac
  states: 9
  held:
    - StableRetry
    - ReceiptMeaning
  broke: []
  unchecked: []
---
# recover a refused or unconfirmed send

A known refusal means the send was not accepted. Nessa can restore the unsent draft if doing so would not overwrite a newer draft.

A missing reply means the outcome is unknown. The original message may already be running. Explicit Retry uses its original IDs and content to recover the same submission. While a queued send still waits, a connection that comes back lets the client ask again under the same IDs, which the gateway answers from the one submission ([calls](../../client/call.md)); if that ends without an answer too, the outcome is unknown. A message that steers a running turn is asked once. From then on, reconnecting alone never resends it. Changing the content is a new action, not recovery of the old one.

```mermaid
stateDiagram-v2
    state "Awaiting send receipt" as Sending
    state "Message not sent" as Refused
    state "Delivery unknown" as Unknown
    state "Retrying original submission" as Retrying
    state "Original receipt or result recovered" as Recovered
    state "Conflict or unresolved evidence" as Unresolved
    [*] --> Sending
    Sending --> Refused: Known refusal or admission never attempted
    Refused --> [*]: Recover draft if not replaced
    Sending --> Unknown: Admission possible but acknowledgement lost
    Sending --> Recovered: Receipt confirmed
    Unknown --> Retrying: Explicit Retry / same operation, IDs, and content
    Retrying --> Recovered: Matching retained request
    Retrying --> Unresolved: SubmissionConflict or SubmissionUnresolved
    Retrying --> Unknown: Acknowledgement remains uncertain
    Unresolved --> Unknown: Fresh read / retain unconfirmed delivery
    Recovered --> [*]: Refresh authoritative view
    note right of Unknown
        Reconnect restores transport and the tab's follow.
        It does not resend a message shown as unknown.
    end note
```

## Several refused messages

Each refused message keeps its own error, diagnostic and typed reason, so one offered again brings its own recovery (such as setting up the agent). The conversation's
error belongs to whichever failure happened last, and one notice slot shows
one failure at a time. A refused message is never lost from the slot: once
nothing newer holds it, the latest refused message is offered again. Whether
the conversation's error is a refused message's own is recorded with it, as
the turn that set it, and never read from the text: a control can fail in the
same words.

Send again sends exactly the refused message, or it is held. `canSendAgain`
in `send-draft.ts` is the one rule, read by the notice and by Send again
alike:

- A draft that holds something is sent only when it is that message's own
  (the draft records which refused message it was put back from) and a send
  would take it, by the same `declineReason` a send asks. An image uploading
  again, a failed upload, or text a send would refuse holds it.
- An empty draft takes a refused message back only if the message was never
  put back before. Once a refused message is in the draft, the draft is its
  only copy: a person who empties it, or sends something else in its place,
  has let it go. The message also has to be whole: an image whose original
  was let go to bound previews survives only as a reference, which a draft
  cannot send.

So the older message of row 2 is one refused while the person was already
typing the next, which is the only way it is never put back.

| # | State | Event | Notice shows | Conversation error |
|---|-------|-------|--------------|--------------------|
| 1 | One refused message | none | Error sending for it | its error |
| 2 | Two refused messages, the older refused while the newer was being typed | Send again on the newer, accepted or still sending | Error sending for the older, with its own error; Send again puts it back in the empty draft (files to upload again) and sends it | cleared |
| 3 | Two refused messages | Send again on the newer, refused again | Error sending for the newer | the newer's new error |
| 4 | A refused message | a control (Close, an answer) fails afterwards | the control failure | the control's error |
| 5 | A refused message and a later control failure | Discard the refused message | the control failure | unchanged |
| 6 | Two refused messages, the newer's error current | Discard the newer | Error sending for the older | the older's error |
| 7 | A refused message | a control fails afterwards in the same words | the control failure | the control's error |
| 8 | Two refused messages, the older pointing at a file by path | Send again on the newer, accepted; then Send again on the older | the older is sent at once, since a file sent by path has nothing to upload | cleared |
| 9 | Two refused messages, the newer sent again and taken, other work typed in the draft | Send again on the older | Send again is held, and nothing is sent; the draft keeps the work | unchanged |
| 10 | A refused message put back in the draft | the person empties the draft, then Send again | Send again is held, and nothing is sent | unchanged |
| 11 | An older refused message whose image original was let go to bound previews | Send again on it | Send again is held, and nothing is sent; Discard still works | unchanged |
| 12 | An older refused message with an image, put back in the draft by Send again | the image uploads again | Send again is held while it uploads, then live; the next press sends it | unchanged |
| 13 | A refused message put back in the draft | the person replaces it with another message and sends that | Send again on the refused message is held, and nothing is sent | cleared |
| 14 | An older refused message with an image, put back in the draft by Send again | the image fails to upload again | Send again is held until the upload is retried from its tile | unchanged |
| 15 | A refused message put back in the draft | the person edits it down to spaces | Send again is held, as a send would be | unchanged |
| 16 | An older refusal because no agent was set up, then a newer message sent | the older is offered again | Error sending for it, with its agent setup recovery | cleared |
| 17 | An answer pressed on a question's card | refused because that question no longer waits, on the first send or on a Retry of an unknown one | the control failure, saying the question is gone; the answer leaves the chat, and never enters the draft | the question is gone |
| 18 | An answer pressed on a question's card, refused for another reason | Send again | it is sent as the answer to the same question | as row 2 or 17 |

Rows 17 and 18 are [DSET-011](../../../../../design/features/agents/decision-settlement.md), tested in
`src/conversation/adapters/store/prepared-operations.test.ts`.

Tests: rows 1 to 4 and 7 in `src/conversation/ui/notification.test.ts`; rows
4 to 7 through the store in `src/conversation/adapters/store/unsent.test.ts`;
rows 2, 8, 9, 10 and 13's Send again through the rendered control in
`src/conversation/ui/conversation-notification.test.ts`, its attachments in
`src/conversation/application/usecases/attachments.test.ts` (rows 11, 12 and 14 to 16 too), and in a real
browser with `verification/eval/turns/stories/turn-refused-messages-send-again.ts`.

## Recovering a lost reply

```mermaid
sequenceDiagram
    participant Panel
    participant Gateway
    participant SDK
    Panel->>Gateway: Submit message with stable ID
    Gateway->>SDK: Accept input
    SDK-->>Gateway: Receipt
    Note over Panel,Gateway: The reply is lost. The panel cannot know the outcome
    Note over SDK: Accepted work may continue
    Panel->>Gateway: Explicit Retry with the same ID and content
    Gateway->>SDK: Find or join original submission
    alt Original receipt or result is recoverable
        SDK-->>Panel: Original receipt or result through gateway
    else Previous delivery cannot be resolved
        SDK-->>Panel: Refuse replay through gateway
    end
```

## Further reading

[Source](../../../../../src/conversation/adapters/store/slice.ts) · [Related source](../../../../../src/conversation/application/usecases/send-draft.ts) · [Related tests](../../../../../src/conversation/adapters/store/unsent.test.ts)

## Bounded rule model

One locally retained submission and two attempts separate acceptance, known refusal and uncertain acknowledgement. Explicit retry retains input identity; unknown is never labeled admitted without a receipt or reconciled view. This is the local recovery design, not proof of gateway deduplication, queued follow-up ordering or provider completion. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section remain outside verification.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.
