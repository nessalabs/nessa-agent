---
id: desktop-chat-dictate-into-the-composer
title: Dictate into the desktop composer
kind: statechart
status: proposed
summary: Done puts the spoken words into the draft of the chat they were spoken
  in, also when another chat is open; Cancel leaves the draft as it was.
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
model:
  spec: tla/services/desktop/chat/ComposerDictation.tla
  config: tla/services/desktop/chat/ComposerDictation.cfg
work:
  - id: capture-and-release
    title: Qualify a local adapter against the shared capture lease
    anchor: { diagram: 0, node: Asking }
  - id: commit-to-the-draft
    title: Insert a current result without sending or replacing edits
    anchor: { diagram: 0, node: Finalizing }
    dependsOn: [ capture-and-release ]
modelCheck:
  sourceRevision: "4506df1c267b71d338779ff1a61d6d6b8f15ea34"
  checker: tlc-1.7.4
  date: 2026-12-29T19:55:56.677Z
  config: tla/services/desktop/chat/ComposerDictation.cfg
  modelDigest: 9027c0752364f042ed20d29d278307d39bbb36d8f116da89a18d3cd0f0fafe2f
  states: 1577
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
    - WordsSurvive
    - UndoOnlyUntouched
    - NoSendWhileSpeaking
    - AskOnlyOnScreen
  broke: []
  unchecked: []
---
# Dictate into the desktop composer

This is a proposal for [#1544](https://github.com/nessalabs/nessa-agent/issues/1544), not available behavior. Press the microphone in the composer, speak, then press **Done**. The words land in the draft at the cursor. **Cancel** leaves the draft as it was. Speech is sent only through the usual Send. Talk stays a separate live voice call.

## One attempt, bound to one chat

A window has at most one attempt. It belongs to the chat and draft it started in, not to the composer on screen. Another chat or another app can come to the front while the person speaks: the attempt goes on and its words still go to its own draft. The attempt id tells a late event from an earlier attempt apart.

```mermaid card=lifecycle title="Dictation attempt"
stateDiagram-v2
    [*] --> Idle
    Idle --> Asking: Microphone pressed [speech model ready, lease free] / bind to this chat, mark the cursor, ask
    Idle --> Idle: Microphone pressed [unavailable or busy] / no request
    Asking --> Recording: Grant [exact reservation] / start local capture
    Asking --> Idle: Denied, Cancel, timeout, or another chat opens / nothing was heard
    Recording --> Recording: Words heard / preview only
    Recording --> Recording: Another chat or app comes to the front / keep listening
    Recording --> Finalizing: Done / seal input and request release
    Recording --> Idle: Capture failed / keep the words heard so far, request release
    Recording --> Idle: Cancel or draft replaced / no draft write, request release
    Finalizing --> Finalizing: Release confirmed [same lease] / ask for the final words
    Finalizing --> Finalizing: Another chat opens / keep going
    Finalizing --> Idle: Final words [current attempt] / insert into its own draft
    Finalizing --> Idle: Failed / keep the words heard so far
    Finalizing --> Idle: Cancel, no words, or draft replaced / no draft write
    class Idle start
    class Asking waiting
    class Recording working
    class Finalizing waiting
```

**Before the microphone opens, leaving ends it.** Permission may be answered late. If another chat is on screen by then, the microphone must not open by itself. A late **grant** carries a resource, so it is released at once. The first press may also need to [download the speech model](../speech-model.md); that wait holds no microphone.

**While listening, leaving changes nothing.** The chat's row in the list shows that it is listening, and the microphone button in any other chat leads back to it. In another app the floating pill of the voice call shows it.

**Every ending is final.** Late words, failures, refusals and grants of an attempt that ended change nothing in a newer one.

## Commit to the draft, not to Send

The workspace draft owner inserts the final words in the same step in which it ends the attempt. It accepts them only from the current attempt after Done, and it reads the draft as it is then. If the draft did not change since the start, they go in at the cursor. If it did, they go at the end, so newer typing is never replaced. Quotes, images and the model choice stay as they are. The words shown while speaking are a preview and are never saved as the draft.

For example, type “Open the report”, press the microphone, say “and check totals”, and press Done. The draft is “Open the report and check totals”. Open another chat before Done, and the words still go to the first chat's draft, not to the one on screen.

- **Send waits.** While that draft is being spoken into, its Send is refused.
  Return means Done first, and a second Return sends.
- **A failure keeps the words.** When recording fails, the words already heard
  go into the draft.
- **Undo after Cancel.** Cancel remembers what was heard until the draft changes.
  Undo puts it in. After newer typing there is nothing to undo.
- **Drafts survive a restart.** [Keeping composer drafts](../workspace/composer-draft-keep.md)
  owns the copy on the disk.

The workspace **Send** owner consumes only the draft the sender selected: its identity, its text revision and its text. If a rendered selection is stale, Send is refused and the live draft stays. The home, dock and Agents reply pill select the shared text through this boundary. See [workspace admission](../workspace/start-a-workspace-session-send-and-retry.md#admit-the-selection-before-delivery).

| What wins at the workspace boundary | Result |
| --- | --- |
| Final, then selection and explicit Send | The selected payload includes the appended text and the owner consumes that exact revision. |
| Selection, then a final or typed edit, then explicit Send | The old revision is refused; the edited draft and any inserted speech stay visible. |
| Explicit Send while this draft is being spoken into | Send is refused and dictation goes on. After Done the person sends the draft with the words in it. |
| Talk's spoken Send, before or after a final | Talk submits only its transcribed speech with no typed selection. The workspace preserves typed and dictated text, and does not retire pending dictation. |
| New editor text arrives before local Send admission | The decision refuses the old selection. With no accepted outbox entry, nothing reaches the source. |
| Talk's first send is refused, then discarded with its pane elsewhere | The failed spoken message goes away. If separate text or attachments remain, New session can reopen their unsent Home. |
| An attachment changes after the composer rendered and before local admission | The old selection is refused, even if its attachment list was empty. Unseen attachments never travel with the old Send. |
| An admitted message's outbox entry disappears while its model is being applied | Do not send to a replacement conversation, even if it has the same ID. |
| A model request settles after its admitted message is retired | The old result cannot clear the replacement's model pick, mark its access as stepped, or send the old message. |
| A transcript confirms a retried message while its model request is pending | Retire the finished model request by request ID. Don't send again, clear a staged pick, or leave the chat waiting for a request that ended. |
| The originating channel is absent when a refused Talk send is discarded | Keep separate unsent input with its own channel, not the currently viewed gateway. It can be reopened when its channel returns. |

The workspace distinguishes a composer selection from who sent the message. Home and the dock submit the text revision and ordered attachment IDs from the render that handled Send, including explicitly empty fields; the Agents reply pill selects text only. A window-wide sequence makes each nonempty text version distinct even when a session key is reused or the text changes back. The [workspace Send owner](../../../../../src/desktop/workspace/application/usecases/sessions.ts) checks the entire selection before enqueuing the message and transferring the matching workspace attachments in the same transition. Send and retry carry the admitted outbox entry through model settlement and into delivery. A retired entry cannot clear a replacement's model pick or send to it; its model request retires by request ID. This does not undo a model request already issued to the source. Talk still records a person as the initiator but selects no composer input, so its first send promotes Home without clearing what was typed. Discarding that send after a refusal leaves separate unsent editor input available from New session in the originating channel. The dictation binding must also survive promotion of a new chat and end when its draft is really replaced. The live workspace decides that, not an editor that may still be painting remembered text during removal.

## Release the microphone independently

The [desktop capture lease](../capture-lease.md) owns admission and exact
release for real Talk and Dictate. The dictation adapter uses that contract;
the draft owner does not make its own microphone decision. At Done the
adapter seals input. Cancel retires the result independently:
**Done → Cancel → Released → Final** frees the confirmed lease but requests
no finalization and makes no draft write. A new owner need not wait for a
former dictation's final result.

## Current boundaries and first-slice limits

This checkpoint covers workspace Send selection, outbox admission and draft consumption. It does not add dictation, a capture lease or speech recognition. An insert must be a draft-owner operation, not a delayed whole-text change from an editor render. [Talk](../workspace/voice-call.md) starts a gateway-backed call and has no shared dictation lease today. The [Talk permission handoff repair](../workspace/talk-permission-handoff.md) landed separately. The [floating panel's send flow](compose-and-send-the-first-message.md) is a separate owner.

This slice is for desktop workspace home and conversation composers only where a local adapter is qualified. Preserve the [macOS 14.0 application minimum](../../../../../src-tauri/tauri.conf.json), existing installations and Talk support. Capability is checked before a reservation or prompt, without probing the microphone. Unsupported operating systems, hardware or locales keep the normal composer and receive no dictation request. Browser fakes do not imply browser or native support. There is no permission prompt or model download at first launch; both wait for the first press. There is no audio upload, retained audio, cloud fallback, spoken reply, global shortcut or shipped Python runtime. Local capture and recognition may hold only transient data for the attempt and must discard it after finalization or retirement. This design does not promise dictation on every supported installation.

The engine picked for the first slice is [tinyasr](https://github.com/dkaraush/tinyasr), which runs in the desktop host. Qualify it on pinned licenses, deployment targets, locales, download footprint, cold/warm start, peak memory, and consented or public clips. Report first-partial and stop-to-final latency percentiles separately from throughput and compare errors, punctuation, names, accents, and silence. Before release, exercise the actual composer in Chromium and WebKit and conversation stress with a deterministic fake, then check a real native microphone separately for denial, no first-launch prompt, stop/cancel, late grants and Talk contention. None of those product or native checks ran in this design change.

## Bounded rule model

The initial state selects one of three bounded schedules:

| Schedule | Explores | Holds fixed |
| --- | --- | --- |
| Route | Two attempts, two drafts, and an away-and-back view sequence; early, late, and repeated final or failure callbacks | No draft edits, replacement, or Talk capture |
| Draft | One attempt; edits, insertion, undo after Cancel, one Send of a captured selection, refusal, Talk's Send, or replacement | One view; Talk Send is an outside event, not a second capture |
| Mic | Two dictation requests and one competing Talk request; denial, cancellation, late grants in both directions, and duplicate releases | One view; no words are delivered |

| Rule | Meaning |
| --- | --- |
| `OnlyLiveStoppedFinal` | Final words count once, from the current attempt, after Done. |
| `OnlyFinalEditsDraft` | A preview never changes the draft. |
| `PreserveLiveDraft` | The insert goes to the attempt's own draft and keeps newer typing. |
| `WordsSurvive` | Opening another chat or a failure does not lose words already heard. |
| `UndoOnlyUntouched` | Undo works only while the draft is as Cancel left it. |
| `AskOnlyOnScreen` | The microphone is asked for only by the chat on screen. |
| `NoSendWhileSpeaking` | A draft is not sent while it is spoken into. |
| `NeverAutoSend` | Dictation never sends. |
| `OnlySelectedDraftIsConsumed` | Send takes exactly the selected draft; Talk takes none. |
| `DisposeLateGrant`, `OnlyMatchingRelease`, `ReleaseRemainsOwed`, `ExclusiveMic` | One owner of the microphone, released exactly once. |
| `OnlyLiveRetires`, `NoRevokedFinalization`, `ReleasedBeforeFinalization` | Old events end nothing newer, and final words are asked for only after release. |

The schedules do not explore every combination. The model assumes the microphone and the engine are available, and abstracts preview drawing, spaces and capitals, attachments and timeouts. The [capture lease model](../capture-lease.md#bounded-rule-model) owns the exact release protocol. Deadlock checking is off because a request may never be answered. There is no fairness or liveness claim.

## Verification and reproduction

Use **Check rules** on this page in Nessa Docs, or run the baseline and the negative controls:

```sh
NESSA_DOCS_ROOT="$NESSA_DOCS_CHECKOUT" node scripts/state-docs/probe-models.mjs \
  --page=desktop-chat-dictate-into-the-composer
```

Each control in [composer-dictation.mjs](../../../../../scripts/state-docs/probes/composer-dictation.mjs) puts one defect into the model, such as dropping the words when another chat opens, and must break the rule named beside it.
