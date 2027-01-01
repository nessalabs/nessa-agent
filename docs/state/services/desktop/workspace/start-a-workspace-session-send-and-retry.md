---
id: "desktop-workspace-start-a-workspace-session-send-and-retry"
title: "start a workspace session, send, and retry"
kind: "statechart"
status: "mixed"
summary: "A new desktop session begins as a local draft."
parent: "desktop-workspace"
sourceRevision: "384b39d3f150885a11c706909b1126f50418dced"
sources:
  - "src/desktop/workspace/application/usecases/sessions.ts"
  - "src/desktop/workspace/application/usecases/panes.ts"
  - "src/desktop/workspace/application/workspace-state.ts"
  - "src/desktop/workspace/model/session-lifecycle.ts"
  - "src/desktop/workspace/model/model-choice.ts"
  - "src/desktop/workspace/adapters/gateway/gateway-views.ts"
  - "src/desktop/workspace/adapters/gateway/gateway-source.ts"
  - "src/desktop/workspace/adapters/gateway/gateway-source.test.ts"
  - "src/desktop/workspace/adapters/gateway/gateway-source-usage-limit.test.ts"
  - "src/desktop/workspace/adapters/store/model-commands.ts"
  - "src/chat-core/model/model-change.ts"
  - "src/chat-core/application/make-model-change.ts"
  - "src/desktop/workspace/adapters/store/model-commands.test.ts"
  - "src/desktop/workspace/adapters/store/effects.ts"
  - "src/desktop/workspace/adapters/store/commands.ts"
  - "src/desktop/workspace/adapters/store/session-commands.ts"
  - "src/desktop/workspace/adapters/store/session-commands.test.ts"
  - "src/desktop/workspace/adapters/in-memory/in-memory-source.ts"
  - "src/desktop/workspace/adapters/in-memory/scripted-replies.ts"
  - "src/desktop/workspace/ui/decisions/decision-answers.tsx"
  - "src/desktop/workspace/ui/decisions/decisions-view.test.tsx"
  - "src/desktop/workspace/ui/transcript/unsent-row.tsx"
  - "src/desktop/workspace/ui/panes/conversation.tsx"
  - "src/desktop/workspace/ui/panes/pending-model-switch.tsx"
  - "src/desktop/workspace/ui/transcript/message.tsx"
  - "verification/eval/turns/stories/model-claude-to-codex.ts"
  - "src/desktop/workspace/application/usecases/sessions.test.ts"
  - "src/desktop/workspace/adapters/in-memory/in-memory-source.test.ts"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/WorkspaceSendAdmission.tla
  config: tla/services/desktop/workspace/WorkspaceSendAdmission.cfg
work:
  - id: composer-admission
    title: Refuse duplicate live message IDs and consume the selected draft on
      admission
    anchor: { diagram: 0, node: Selected }
modelCheck:
  sourceRevision: "26888ec3f0a14cabf293886e922d5ac6387aa53d"
  checker: tlc-1.7.4
  date: 2026-11-30T06:22:26.307Z
  config: tla/services/desktop/workspace/WorkspaceSendAdmission.cfg
  modelDigest: 7060cd0fc3410a6095ec6e7b2199ba5c2d880713ae4a6fe331b4be65a81dd201
  states: 54
  held:
    - UniqueLiveRows
    - ExactReceiptSettlement
    - ConsumeSelectedInput
    - EligibleSelectionOnly
    - RefusalKeepsInput
  broke: []
  unchecked: []
---
# start a workspace session, send, and retry

A new desktop session begins as a local draft. Sending keeps a stable input ID so a retry can refer to the same message.

## Admit the selection before delivery

Home and conversation Send select a text record and ordered attachment IDs from
the render that handled the action. The workspace checks the selection against
its live input. It refuses IDs already held in the session outbox and clears
a selected whitespace record when its attachments make the Send admissible.

```mermaid card=lifecycle title="One new workspace Send"
stateDiagram-v2
    [*] --> Selected: Composer submits rendered input
    Selected --> NotAsked: Duplicate live outbox ID, stale selection, or no payload / keep workspace input
    Selected --> Admitted: New ID and matching nonempty payload / transfer selected input and append one row
    Admitted --> WaitingForTurn: Busy with a model change requested or an earlier row waiting
    Admitted --> Selecting: Idle and a selection needs confirmation
    WaitingForTurn --> Selecting: Idle and first row has a pick or explicit retry / check target
    WaitingForTurn --> PendingReceipt: Idle and first row inherited current selection / send with guard
    WaitingForTurn --> Unsent: Inherited selection changed or earlier change refused or unknown
    WaitingForTurn --> Retired: Remove or lose access
    Selecting --> WaitingForTurn: Turn running / keep attempt
    Selecting --> Unsent: Refused or unconfirmed / retain target
    Selecting --> Retired: Row removed or access lost / ignore late answer
    Selecting --> PendingReceipt: Already current / send with expected selection
    Selecting --> ReadingSelection: Applied receipt / follow again for a fresh view
    ReadingSelection --> PendingReceipt: Usable view and exact row held / send with original guard
    ReadingSelection --> NeedsSnapshot: Read failed or selection missing / keep message unsent
    NeedsSnapshot --> ReadingSelection: Retry / read again without repeating change
    ReadingSelection --> Retired: Row or session replaced / ignore late result
    Admitted --> PendingReceipt: No change needed / ask source
    PendingReceipt --> Unsent: Selection changed / keep original target
    Unsent --> Refreshing: Retry after selection changed / follow again for a fresh view
    Refreshing --> Unsent: Snapshot unavailable, personal selection unusable or team profile unconfirmed
    Refreshing --> Selecting: Usable personal chat snapshot and row held / compare captured target
    Refreshing --> PendingReceipt: Team snapshot and profile refreshed and row held / use current profile
    Refreshing --> Retired: Row removed or access lost
    Unsent --> Selecting: Other retry / reuse only an unconfirmed attempt
    Unsent --> WaitingForTurn: Retry while busy and selection needed
    Admitted --> Retired: Exact row removed before source dispatch
    PendingReceipt --> AnswerUnconfirmed: owner answer may have arrived / withhold Retry
    PendingReceipt --> Unsent: connection fails before submission / allow Retry
    AnswerUnconfirmed --> AnswerUnconfirmed: list drops the ask
    AnswerUnconfirmed --> Settled: accepted transcript retires this message / check original decision
    AnswerUnconfirmed --> Retired: person dismisses row or session removed
    class AnswerUnconfirmed uncertain
    PendingReceipt --> Settled: Other receipt [exact row still held] / settle its delivery
    PendingReceipt --> Settled: Accepted transcript retires the matching row
    PendingReceipt --> Retired: Session removed / ignore later receipt for local settlement
    class Selected start
    class Admitted working
    class WaitingForTurn waiting
    class Selecting working
    class PendingReceipt waiting
```

| Order at the workspace boundary | Result |
| --- | --- |
| First source call is pending; a different new Send needs its ID in the same session | Refuse the second Send before promoting Home, consuming either selected input, or calling the source. The original row stays unchanged and its own receipt can still settle it. |
| A receipt marks the first row delivered but the transcript has not replaced it; a new Send needs its ID | Refuse the new Send while the row is still held. An explicit retry is a different action on the existing row. |
| A whitespace record and its matching attachments are selected | Send the attachments with no text. In the same local transition, transfer the attachments and clear the selected text record. |
| The rendered text or attachment selection became stale | Refuse admission and retain the current input; no row or call is created. |
| The selected text is whitespace and there are no selected attachments | There is nothing to send. Keep the selected record, with no row or source call. |

The workspace makes this decision once, before source effects. The row is the
local delivery attempt; the message ID identifies the one row the outbox still
holds in that session. This is not provider idempotency or a permanent reservation
of the ID. Spoken Send supplies no composer selection and preserves typed input.

In a team chat the profile picker supplies the turn's agent and model alongside
the binding. Other established chats keep the composer's selection on each row.
The followed view supplies the current agent and model together. An applied
receipt confirms one request. Before releasing the queue, the workspace follows
the chat again for a fresh view and checks the
latest accepted transcript. The gateway checks the original message guard.
The composer previews a pending switch from the current model to the staged
pick. Changing the pick updates the preview. Picking the current model clears
it. Send initiates the switch.
The outbox shows the bubble immediately, with “Switching to” and the provider
mark during a change. Saved handoffs show “Switched to” with that mark above
the message.
Waiting and failed rows continue to show their local controls.

After a stale selection refusal, Retry waits for a fresh snapshot before deciding
whether to change selection or send directly. Personal Retry checks the same
session, revision and agent/model pair as the read after an applied receipt.
The source checks the view before publication while a selection
read is waiting. The command checks the latest accepted view before routing.
An unusable snapshot leaves the row available for Retry and keeps a waiting
sibling asleep.
A lost model change receipt keeps that method and request ID. A refusal or a selection change
in another window lets Retry choose again for the same target. Removing an
unconfirmed request leaves its identity available to the next matching row.
See [conversation handoffs](../../../../design/conversation-handoffs.md).

An owner answer follows the [shared answer flow](needs-you-viewer.md).
The #2268 regressions in `decisions-view.test.tsx` distinguish
loss of the answer receipt from a refusal before the question changed.
`gateway-source.test.ts` checks connection rejection and expiry on either
side of submission. A late transcript can still prove delivery while the
unconfirmed row remains in the outbox.

The model check covers composer admission. The source review also covers
the waiting and selection transitions for #2268, checked
by `model-commands.test.ts`, `gateway-source.test.ts` and
`gateway-source-usage-limit.test.ts`.

## Order of selection changes

A is the original selection, B the captured target, and C another window’s
choice. The same ordering applies to native model changes and agent switches.
Summary revisions count local publications and cannot date a gateway commit.

| Gateway order or event | Workspace action and result |
| --- | --- |
| A → B, old A still visible or B already shown | Wait for a fresh view. With B current, a queued return to the original agent uses one switch. |
| A → C → B, C observed before the answer | Fresh B supplies the next send without a pick. |
| A → B → C, no B frame | Keep B on the original message. Show C and use C for the next send without a pick. |
| A follower already queued on B when C becomes current | Whether the earlier submission succeeded or its guard failed, keep the follower unsent. “Send on B” refreshes and retries with its original ID, words and guard. |
| The change to B is refused or its outcome is unknown | Fail the waiting followers that inherited B. Stop at the next deliberate pick, including another pick of B. Explicit retry reuses an unresolved request and starts a new one after refusal. |
| A → B → A, no B frame | Accept fresh A even when its contents are unchanged and the summary stays silent. |
| Lost B receipt replayed after C | Reuse the original method and request ID. Fresh C wins. |
| Fresh B, then C accepted before the waiting command resumes | The transcript revision check keeps C. A view from the follow that was let go is ignored. |
| Snapshot times out, is refused, or lacks a usable pair | Leave the message retryable. Require a fresh read before further routing. Retry sends the original guard without repeating the successful mutation. |
| Personal Retry reads idle with a missing model ID or mismatched agent and provider | Keep the last accepted transcript. The sibling stays queued until a usable frame arrives. |
| Queued row still needs a snapshot | Hold followers until retry or discard. After discard the next row reads before choosing a method. |
| A preference refresh replaces a pending selection refresh | Keep the selection requirement with the waiting reads. A snapshot without a usable selection does not reach the outbox. |
| One selection read expires while another is pending | The remaining read still requires a usable selection, even after the chat is followed again. |
| The last selection read fails or times out before a preference change | The preference read requires a fresh snapshot and can publish it without a usable selection. |
| New Send while a snapshot is still required | Refresh before capturing a selection. If the person changes the staged pick during the read, keep the new pick and leave the input unsent. |
| Row, session or attempt replaced during either wait | Ignore the stale result. A new staged pick, including a repeat of B, belongs to the next send. |

## Start and retry in the current channel

Sending or retrying a local session requires its channel to remain in the
current index. Discarding the last failed outbox message removes the
provisional session if the source has not confirmed it. Separate typed text
and attachments remain a draft in the originating channel, even when it is absent or its
pane is no longer showing it. An off-pane draft opens again only when the
originating channel is available and a new session is requested there.

The current-channel decision is checked again immediately before a local
message reaches the source. An index can replace the channel list after the
composer stages a message and before the asynchronous delivery continuation.

| Channel when send or retry starts | Channel before source dispatch | Result |
| --- | --- | --- |
| Present | Present | Send the staged message under its stable ID. |
| Missing | Missing | Do not stage or send a message. |
| Present | Missing | Mark the staged message failed with a channel-unavailable explanation; do not call the source. A retry may use the same ID if the channel returns. |
| Present | Removed after source dispatch | Settle from the source's answer or later update; the window cannot retract the request. |

These rows apply to drafts and sessions the source has not confirmed. An
established session is sent under its source-owned identity without a local
`start` channel.

| Discard the last failed message in a session the source never confirmed | Result |
| --- | --- |
| Composer text or attachments existed before discard | Keep the draft with the original channel. If off-pane, wait for that channel to be available and a new session there; another gateway cannot reopen it. |
| No separate input, still shown, and the original channel is listed or the window's chosen fallback is on the same gateway | Restore the draft in that channel. The failed message's attachments can return to its composer, along with their text if nothing is typed. |
| No separate input and the session is unshown | Forget the provisional session rather than keep a draft from the discarded row. |
| No separate input, still shown, original channel absent, and the chosen fallback is missing or on another gateway | Forget the provisional session and close its pane. The window does not search other channels for a fallback. |

Attachments return from the failed row only if the composer does not already
hold its own attachments. Returning them fills the message's words only if
the composer has no non-whitespace text. These returned fields are distinct
from the separate input present before discard that can keep an off-pane draft.

The selected [connection mode](README.md#connection-modes) decides where the message goes. Gateway mode sends through the workspace client; sample mode produces scripted replies. A sample reply does not prove a provider ran.

```mermaid
stateDiagram-v2
    [*] --> Draft: New session identity
    Draft --> Sending: First nonempty send [channel current] / provisional summary and outbox
    Sending --> AwaitingReplacement: Source accepted / clear sending mark
    Sending --> Failed: Typed refusal or unknown outcome
    Failed --> Sending: Retry [channel current] / same message identity
    Failed --> Draft: Discard empties outbox [session not yet confirmed, shown, separate input or usable home] / restore eligible input
    Failed --> Kept: Discard empties outbox [session not yet confirmed, unshown, separate input] / retain original channel
    Failed --> Forgotten: Discard empties outbox [session not yet confirmed, no separate input, unshown or no usable home]
    Sending --> Confirmed: Replacement includes message identity
    AwaitingReplacement --> Confirmed: Replacement includes message identity
    Failed --> Confirmed: Replacement includes message identity
    Draft --> Forgotten: Pane stops showing draft without explicit close [no text record or attachments]
    Draft --> Forgotten: Its pane is explicitly closed
    Draft --> Kept: Pane stops showing draft without explicit close [text record or attachments]
    Kept --> Draft: Originating channel available and new session asked for there
    note right of Sending
        One message's delivery projection.
        Source replacement removes its outbox entry.
        This chart summarizes local delivery state.
        Sample replies are not provider execution evidence.
    end note
```

## Further reading

[Source](../../../../../src/desktop/workspace/application/usecases/sessions.ts) · [Related source](../../../../../src/desktop/workspace/model/session-lifecycle.ts) · [Related tests](../../../../../src/desktop/workspace/application/usecases/sessions.test.ts)

## Model coverage

The bounded model covers one session, two candidate rows, one rendered
whitespace selection, one possible edit, and zero or one attachment. The first
row has no composer selection; the second can reuse its message ID or use a
different one. Source dispatch and receipt are separate steps, so a new Send
can compete before or after the receipt. The environment may stop without
returning a receipt, so deadlock checking is off and the model makes no
liveness claim. It does not model other sessions, transcript replacement,
model requests, provider effects, or channel recovery. [Panel retry](../chat/recover-a-refused-or-unconfirmed-send.md)
and [submission scheduling](../../sdk/scheduling.md) remain separate owners.

## Verification and reproduction

The two admission defects reproduced at `d930642064cd67d671c08158c42d88b7ba7f26e7`.
The source checkpoint identifies the repaired workspace rule and the browser
regression that distinguishes a source-backed upload from an optimistic row.

On 2026-11-30, Nessa Docs renderer revision
`108883365cc01e9c8996423739b65ef1c29acd8c` ran TLC 1.7.4 with pinned Java 21
and limits of 2,000 distinct states and 20 seconds per run. The unmodified
model explored 54 distinct states and held all five rules. Its spec SHA-256 is
`e15a757de1f4bbcf201f940220f14bdd2e7352d5ffb3c6072d2e4c724d7bb526`; its config
SHA-256 is `922485180f313d777d0730804e7452d842a2abd00237e6f03c77e0803a8a86c3`.
Run the baseline and controls from the repository root with a built renderer
and existing checker cache:

```sh
NESSA_DOCS_ROOT=/absolute/path/to/nessa-docs \
  node scripts/state-docs/probe-models.mjs --page=desktop-workspace-start-a-workspace-session-send-and-retry
```

| Deliberate defect | Expected and observed failure | Witness reviewed |
| --- | --- | --- |
| Admit a second row with the first row's ID | `UniqueLiveRows`, `ExactReceiptSettlement` | Two rows hold the same ID. The second row's receipt settles the first and leaves the second pending. |
| Leave selected whitespace behind when attachments are sent | `ConsumeSelectedInput` | The attachment leaves the composer, but the admitted selection's draft revision remains. |
| Admit a stale whitespace selection | `EligibleSelectionOnly` | A newer draft revision arrives after selection, and the old selection is admitted. |
| Admit whitespace without attachments | `EligibleSelectionOnly` | A matching whitespace selection is admitted with no attachment. |
| Clear input when refusing a duplicate ID | `RefusalKeepsInput` | The second Send is refused and no row is appended, but its draft record disappears. |

The model self-review traced the command, reducer and receipt separately.
The source checks that the exact attempt is still held, but settlement looks
up its ID; the model leaves that first-match lookup unchanged so an admission
mutation can demonstrate the mismatch. The command's empty-payload path returns
before admission, whereas the reducer refuses a stale selection or an ID held
in the same outbox. Independent review found that the first model did not
assert that a refusal preserves input. The model now keeps a snapshot of the
offered input and checks that a refusal leaves it unchanged. No rules broke or
were unchecked in the baseline; the five controls broke only the listed rules
and left none unchecked. These checks do not prove implementation behavior.

The new command regressions reproduced both findings with the published
source: the second request settled the first row while its receipt was still
held, and an accepted file left two spaces in Home's draft record. Each
one-rule revert failed only its corresponding regression. On the repaired
source, the duplicate returns without changing workspace state or calling the
source. The first receipt settles its own row; that delivered row still holds
the ID until the transcript takes it. The attachment-only Send transfers the
exact file and clears the matched record, while stale and empty selections
leave the state unchanged.

Production Chromium and WebKit each passed the scoped attachment stress run
with a separate disposable gateway. The attachment-only Send clears the
selected input, and the user row displays the exact file after the optimistic
row is replaced. Marking the rendered tile as optimistic made Chromium fail
this assertion even though the gateway completed the turn. This check does
not exercise a live provider or microphone.

The production desktop smoke check exercised the real composer with the
sample source in Chromium and WebKit, in both workspace layouts. Three
spaces alone disabled Send. After choosing a file and sending, the repaired
build had zero field characters, zero composer attachment tiles and one
conversation titled by the file in each run. Reverting only text consumption
left all three spaces in all four runs. This check measures the local composer,
not a gateway upload or provider response.

The scoped production conversation stress `attach` step also sent a file from
a whitespace-only draft through the gateway to the scripted agent. Chromium
passed with one and with three attachment cycles: the field cleared, the
gateway recorded a completed turn with the file and no text, and the
transcript showed the file. The run used the shared prebuilt gateway, with the
unrelated restore fixture disabled. Reverting text consumption failed just
the attachment step in Chromium because the field kept its three spaces.
The WebKit stress run stopped before the step because the packaged connection
policy probe did not report a violation.
