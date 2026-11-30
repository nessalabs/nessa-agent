---
id: desktop-chat-dictate-into-the-composer
title: Dictate into the desktop composer
kind: statechart
status: proposed
summary: Stop adds finalized speech to the current draft; Cancel discards it
  without sending.
parent: desktop-chat
sourceRevision: "4506df1c267b71d338779ff1a61d6d6b8f15ea34"
sources:
  - src/desktop/ui/composer.tsx
  - src/desktop/ui/home.tsx
  - src/desktop/workspace/ui/panes/conversation.tsx
  - src/desktop/workspace/ui/overview/reply-pill.tsx
  - src/desktop/workspace/adapters/store/session-commands.ts
  - src/desktop/workspace/adapters/store/session-commands.test.ts
  - src/desktop/workspace/adapters/store/model-commands.ts
  - src/desktop/workspace/adapters/store/model-commands.test.ts
  - src/desktop/workspace/adapters/store/remembered-session.ts
  - src/desktop/workspace/application/usecases/sessions.ts
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/voice/adapters/store-chats.ts
  - src/desktop/voice/ui/composer-voice.ts
  - src/desktop/voice/application/voice-controller.ts
  - src/desktop/voice/adapters/webrtc-transport.ts
  - src/desktop/voice/adapters/webrtc-transport.test.ts
  - src-tauri/Info.plist
  - src-tauri/tauri.conf.json
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Finalizing
    section: Commit to the draft, not to Send
  - diagram: 1
    node: Releasing
    section: Release the microphone independently
model:
  spec: tla/services/desktop/chat/ComposerDictation.tla
  config: tla/services/desktop/chat/ComposerDictation.cfg
work:
  - id: capture-and-release
    title: Qualify local capture and shared microphone ownership
    anchor: { diagram: 1, node: Releasing }
  - id: commit-to-the-draft
    title: Insert a current result without sending or replacing edits
    anchor: { diagram: 0, node: Finalizing }
    dependsOn: [ capture-and-release ]
modelCheck:
  sourceRevision: "4506df1c267b71d338779ff1a61d6d6b8f15ea34"
  checker: tlc-1.7.4
  date: 2026-11-30T01:12:53.355Z
  config: tla/services/desktop/chat/ComposerDictation.cfg
  modelDigest: 375038c1c0541e0f8536c46804a7a6044957fa2ea262135bf3e973456ac5d239
  states: 1582
  held:
    - OnlyLiveStoppedFinal
    - OnlyFinalEditsDraft
    - PreserveLiveDraft
    - NeverAutoSend
    - DisposeLateGrant
    - OnlyMatchingRelease
    - OnlyLiveRetires
    - OnlySelectedDraftIsConsumed
    - ReleaseRemainsOwed
    - NoRevokedFinalization
    - ExclusiveMic
    - ReleasedBeforeFinalization
  broke: []
  unchecked: []
---
# Dictate into the desktop composer

This is a proposal for [#1544](https://github.com/nessalabs/nessa-agent/issues/1544), not available behavior. In an eligible desktop composer, start **Dictate**, speak, then use **Stop dictation** to append finalized speech to the editable draft. **Cancel dictation** discards speech. Dictated draft text is submitted only through the existing explicit Send path. The proposed desktop workspace dictation owner coordinates these actions; Talk remains a separate live voice call.

## One attempt in one composer

The workspace binds a new attempt to the starting composer surface and its current draft identity: window, pane lifetime, and draft incarnation. A generation distinguishes later attempts in that same composer. Rerender and Talk-driven promotion from home to conversation keep that binding when they keep the pane and draft. Navigation away, pane removal, window dismissal, true draft replacement and successful consumption of the selected draft retire the binding, even if the same session or pane key later returns. An adapter posts events with their original attempt identity; it does not look up the focused editor.

```mermaid card=lifecycle title="Dictation attempt"
stateDiagram-v2
    [*] --> Idle
    Idle --> Asking: Dictate [available and microphone free] / bind attempt and ask
    Idle --> Idle: Dictate [unavailable or busy] / no request
    Asking --> Recording: Grant [exact current reservation and binding] / start local capture
    Asking --> Idle: Matching denial, Cancel, timeout, or target retirement
    Recording --> Recording: Current partial / preview only
    Recording --> Finalizing: Stop dictation / seal input and request release
    Recording --> Idle: Cancel, capture failure, or target retired / retire and request release
    Finalizing --> Finalizing: Release confirmed [same lease and live result] / request local final text
    Finalizing --> Idle: Nonempty final [current, issued, and binding live] / append and retire
    Finalizing --> Idle: Cancel, current empty final, failure, timeout, or target retirement / no draft write
    class Idle start
    class Asking waiting
    class Recording working
    class Finalizing waiting
```

Only Cancel is offered while waiting for permission. Stop is a recording action, not a toggle for Cancel, and it is not the composer's existing Stop-agent action. Cancel, navigation and other invalidation events retire synchronously; they do not wait for a callback to make the editor safe. Stop does not make the result irrevocable: Cancel or navigation can still win before the final commit. A deadline or failure discards the attempt and keeps its cleanup obligation. A duplicate or retired partial, final, refusal, or completion cannot update the new attempt or its draft. A late **grant** is different: it carries a resource to dispose.

## Commit to the draft, not to Send

The workspace draft owner serializes retirement and final insertion with edits at the same mutation boundary. It accepts one nonempty final only for the still-current stopped attempt with the original binding still live. It reads the **current** draft and appends at its end with a separator when needed, never replacing a selection or restoring a text snapshot from Start. Changes made before the final, including deleting the original text, remain in effect; other inputs such as attachments and model choice are untouched. Partials may be shown separately, never saved to the draft. Empty or whitespace-only final text makes no change.

For example, type “Open the report”, dictate “and check totals”, then change “report” to “budget” while Stop is finalizing. The draft becomes “Open the budget and check totals”. If you go to another pane first, neither draft receives the result. If the final commits first, its text is ordinary editable draft text, and a subsequent Cancel cannot undo it. A dictation callback has no submission capability.

The workspace **Send** owner consumes only the draft snapshot selected by the sender: draft identity, text revision within that identity, and selected text. A replacement may have the same text and revision number, so it must still refuse the old selection. Local admission compares that selection to the live draft, enqueues the selected payload, and consumes the matching draft in one workspace decision. If a rendered selection is stale, refuse locally and keep the entire live draft; the person can review it and Send again. Do not substitute newer text, subtract a matching substring, or clear the current draft because the sender was a person. The home, dock and Agents reply pill select the shared text through this boundary. See [workspace admission](../workspace/start-a-workspace-session-send-and-retry.md#admit-the-selection-before-delivery) for attachment-only Send and live outbox IDs.

| What wins at the workspace boundary | Result |
| --- | --- |
| Final, then selection and explicit Send | The selected payload includes the appended text and the owner consumes that exact revision. |
| Selection, then a final or typed edit, then explicit Send | The old revision is refused; the edited draft and any inserted speech stay visible. |
| Exact explicit Send, then final | The accepted selection is consumed and dictation is retired before delivery; the old final cannot populate the replacement draft. |
| Talk's spoken Send, before or after a final | Talk submits only its transcribed speech with no typed selection. The workspace preserves typed and dictated text, and does not retire pending dictation. |
| New editor text arrives before local Send admission | The decision refuses the old selection. With no accepted outbox entry, nothing reaches the source. |
| Talk's first send is refused, then discarded with its pane elsewhere | The failed spoken message goes away. If separate text or attachments remain, New Session can reopen their unsent Home. |
| An attachment changes after the composer rendered and before local admission | The old selection is refused, even if its attachment list was empty. Unseen attachments never travel with the old Send. |
| An admitted message's outbox entry disappears while its model is being applied | Do not send to a replacement conversation, even if it has the same ID. |
| A model request settles after its admitted message is retired | The old result cannot clear the replacement's model pick, mark its access as stepped, or send the old message. |
| A transcript confirms a retried message while its model request is pending | Retire the finished model request by request ID. Don't send again, clear a staged pick, or leave the chat waiting for a request that ended. |
| The originating channel is absent when a refused Talk send is discarded | Keep separate unsent input with its own channel, not the currently viewed gateway. It can be reopened when its channel returns. |

The workspace distinguishes a composer selection from who sent the message. Home and the dock submit the text revision and ordered attachment IDs from the render that handled Send, including explicitly empty fields; the Agents reply pill selects text only. A window-wide sequence makes each nonempty text version distinct even when a session key is reused or the text changes back. The [workspace Send owner](../../../../../src/desktop/workspace/application/usecases/sessions.ts) checks the entire selection before enqueuing the message and transferring the matching workspace attachments in the same transition. Send and retry carry the admitted outbox entry through model settlement and into delivery. A retired entry cannot clear a replacement's model pick or send to it; its model request retires by request ID. This does not undo a model request already issued to the source. Talk still records a person as the initiator but selects no composer input, so its first send promotes Home without clearing what was typed. Discarding that send after a refusal leaves separate unsent editor input available from New Session in the originating channel. The future dictation binding must also survive promotion and retire on genuine replacement. The live workspace decides that binding, not an editor that may still be painting remembered text during removal.

## Release the microphone independently

One desktop-app-local admission boundary covers both the dictation capture adapter and the existing Talk capture path, including Talk's reconnect/resume. It admits at most one owner/reservation. Neither action cancels, pauses, steals from, or queues behind the other: a competing action gets a busy outcome before capture or a permission prompt. A paused call that has released capture does not reserve it; resume competes normally. Existing transport cleanup remains the owner of its own resources. An in-app claim is not a promise of exclusive use across other applications.

```mermaid card=lifecycle title="Microphone reservation and cleanup"
stateDiagram-v2
    [*] --> Free
    Free --> Reserved: Explicit live capture request accepted
    Reserved --> Owned: Matching grant / pass handle to owner
    Reserved --> Free: Matching denial, expiry, or retirement / invalidate request
    Owned --> Releasing: Stop, cancel, owner retirement, or failure / stop capture
    Releasing --> Free: Matching physical release confirmed / settle lease only
    Releasing --> Releasing: Competing request or uncertain release / keep unavailable
    Free --> Free: Late grant / dispose its handle
    Reserved --> Reserved: Late grant for another request / dispose its handle
    Owned --> Owned: Late grant for another request / dispose its handle
    Releasing --> Releasing: Late grant for another request / dispose its handle
    class Free start
    class Reserved waiting
    class Owned working
    class Releasing waiting
```

At Stop, the adapter seals input and starts closing its capture handle. Cancel retires the result independently: **Stop → Cancel → Released → Final** must free the confirmed lease, request no finalization, and ignore the final. Neither Cancel nor a release timeout acknowledges physical cleanup. The slot stays busy until the exact closing handle has stopped; a stale or duplicate acknowledgment cannot release its replacement. A denial for a retired reservation must not retire a newer request.

A permission request may outlive cancellation. The adapter must stop the exact handle from a late grant without affecting a newer dictation lease or Talk. The model assumes each platform request settles once with at most one granted resource; the adapter must deduplicate delivery by request and resource before the workspace sees it. Replayed acknowledgments are allowed, and re-observing the same admitted handle is not permission to stop the live resource. A platform can briefly create a handle before callback delivery; native qualification must verify cleanup and indicators. The separately modeled [Talk permission handoff repair](../workspace/talk-permission-handoff.md) is a prerequisite to sharing the admission boundary, not an implementation in this change.

## Current boundaries and first-slice limits

This checkpoint covers workspace Send selection, outbox admission and draft consumption. It does not add dictation, a capture lease or speech recognition. An append must still be a draft-owner operation, not a delayed whole-text change from an editor render. [Talk](../workspace/voice-call.md) starts a gateway-backed call and has no shared dictation lease today. The [floating panel's send flow](compose-and-send-the-first-message.md) is a separate owner.

This slice is for desktop workspace home and conversation composers only where a local adapter is qualified. Preserve the [macOS 13.5 application minimum](../../../../../src-tauri/tauri.conf.json), existing installations and Talk support. Capability is checked before a reservation or prompt, without probing the microphone. Unsupported operating systems, hardware or locales keep the normal composer and receive no dictation request. Browser fakes do not imply browser or native support. No first-launch permission prompt or model download, audio upload or retained audio, cloud fallback, spoken replies, global shortcut, or new shipped Python runtime. Local capture and recognition may hold only transient data for the attempt and must discard it after finalization or retirement. This design neither chooses an engine nor promises feature coverage on every supported installation.

Before selecting an adapter, qualify the issue's candidates and coverage baselines on pinned licenses, deployment targets, locales, download footprint, cold/warm start, peak memory, and consented or public clips. Report first-partial and stop-to-final latency percentiles separately from throughput and compare errors, punctuation, names, accents, and silence. Before release, exercise the actual composer in Chromium and WebKit and conversation stress with a deterministic fake, then check a real native microphone separately for denial, no first-launch prompt, stop/cancel, late grants and Talk contention. None of those product or native checks ran in this design change.

## Bounded rule model

The [verification and reproduction record](#verification-and-reproduction) covers one proposed dictation model. Its initial state selects one of three bounded schedules:

| Schedule | Explores | Holds fixed |
| --- | --- | --- |
| Route | Two attempts, two draft keys, and an away-and-back view sequence; early, late, and repeated final or failure callbacks | No draft edits, replacement, or Talk capture |
| Draft | One attempt; a captured render selection and one Send; edits, final insertion, refusal, Talk's unselected Send, or replacement | One view; Talk Send is an external workspace event, not a second capture |
| Microphone | Two dictation requests and one competing Talk request or resume; permission denial, cancellation, late grants in both directions, and duplicate release acknowledgments | One view; no final text is delivered and no draft changes |

The finite schedules do not explore every combination of these dimensions. The model assumes capability eligibility, abstracts preview rendering, whitespace normalization, attachments and release timeouts, and tracks physical release as an obligation independent of the current result. It treats late-handle disposal as a required adapter boundary step; the Talk transport handshake and two Talk attempts are modeled separately. Conflicting starts are disabled, so busy feedback and absence of a queued retry are not separately checked. Deadlock checking is off because the environment can quiesce, including without answering a request or confirming cleanup. There is no fairness or liveness claim. Existing Talk and Send models retain their checkpoints and were not rerun.

## Verification and reproduction

On 2026-11-29, Nessa Docs renderer revision `108883365cc01e9c8996423739b65ef1c29acd8c` ran TLC 1.7.4 with pinned Java 21, capped at 2,000 distinct states and 20 seconds. The unmodified model explored 1,582 distinct states: all 12 rules held, none broke or were unchecked. Its spec SHA-256 is `9eb363cd252fec424d9366872f96aca775bad473aed9a952e45417d84dd4a174` and its config SHA-256 is `d856d06588230861607131fa8ba7d7b9b0c0d44a8a48dbc1ef53dbe358ef11b7`.

Open this page in Nessa Docs and use **Check rules** to reproduce the baseline. To reproduce the negative controls, from the repository root point the harness to a built Nessa Docs checkout and its installed checker binaries:

```sh
node docs/state/tla/services/desktop/chat/ComposerDictation-controls.mjs \
  "$NESSA_DOCS_CHECKOUT" "$TLC_JAVA" "$TLC_JAR"
```

All 30 dictation controls broke the expected rules without leaving any rule unchecked. The harness changes one behavior at a time in memory, invokes the same checker on temporary files, and checks both the rule set and the intended failure window. It prints the complete witness states without writing a mutant receipt.

| Deliberate defect | Expected and observed broken rule | Required witness |
| --- | --- | --- |
| Accept a final before Stop, after Cancel, after navigation, after a completed insert, or from a retired run during a new finalization | `OnlyLiveStoppedFinal` | Each final writes in its forbidden window, including a replay that inserts twice |
| Consume by initiator, use a stale selection, or submit the wrong payload | `OnlySelectedDraftIsConsumed` | Talk preserves pending and inserted dictation; a stale render selection cannot consume a changed or replaced draft; a current post-final selection sends exactly what was selected |
| Use the original draft instead of the current draft | `PreserveLiveDraft` | A concurrent edit or deletion is replaced by the old text plus speech |
| Save a current or retired partial, or submit a final as a message | `OnlyFinalEditsDraft` for both partials; `NeverAutoSend` for submission | A partial writes the draft during capture or after restart; a successful final marks a dictation-originated submission |
| Fail to dispose a late grant for dictation, or for Talk | `DisposeLateGrant` | In each direction an inactive request leaves an undisposed handle while its competitor owns the lease |
| Start Talk while dictation releases, or start dictation while Talk releases | `ExclusiveMic`, `ReleaseRemainsOwed` | Each premature start takes the still-closing lease |
| Let an old release confirmation clear a newer lease | `OnlyMatchingRelease`, `ReleaseRemainsOwed` | Acknowledgment for one closed handle clears a different release in flight |
| Issue finalization when Stop requests release | `ReleasedBeforeFinalization`, `NoRevokedFinalization` | Finalization starts while the lease is still releasing and can survive a later cancellation |
| Free the lease and erase its release bookkeeping on Cancel, or let Released issue finalization afterward | `ReleaseRemainsOwed`, `NoRevokedFinalization` respectively | Independently recorded grants and acknowledgments preserve the outstanding obligation; canceled results cannot be revived |
| Accept an old denial, capture failure or empty final, or retire after a refused Send | `OnlyLiveRetires` | A stale callback retires a different request or a refused Send kills a live attempt |

Independent review of the first design blocked it: the earlier Talk send path cleared text it did not select, cancellation and release needed independent witnesses, and the Talk abort handoff was not safe under the reproduced ordering. A separate review of the rework challenged clearing both lease fields, attempting stale peer setup, replacement with identical text and revision, and accepting the wrong payload. The models now include those windows, and the reviewer rechecked the changes. Responsibility for the Talk track handoff stays with its own prerequisite.
