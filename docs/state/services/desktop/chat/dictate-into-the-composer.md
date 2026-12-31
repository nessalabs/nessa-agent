---
id: desktop-chat-dictate-into-the-composer
title: Dictate into the desktop composer
kind: statechart
status: implemented
summary: Done puts the spoken words into the draft of the chat they were spoken
  in, also when another chat is open; Cancel leaves the draft as it was.
parent: desktop-chat
sourceRevision: "fdd09b59e2606a209e6024927a085f4c7b7469cb"
sources:
  - src/dictation/application/dictation-controller.ts
  - src/dictation/application/dictation-controller.test.ts
  - src/desktop/dictation/application/dictation-pill.ts
  - src/dictation/application/spoken-boxes.ts
  - src/dictation/ui/spoken-field.ts
  - src/dictation/ui/speak-button.tsx
  - src/dictation/adapters/microphone.ts
  - src/dictation/adapters/host-speech.ts
  - src/desktop/dictation/adapters/store-drafts.ts
  - src/dictation/ui/dictation-context.tsx
  - src/desktop/dictation/ui/composer-dictation.ts
  - src/composition/panel-dictation.ts
  - src/capture/adapters/microphone.ts
  - src/desktop/ui/composer-dictation.tsx
  - src/desktop/ui/composer.tsx
  - src/dictation/model/spoken-words.ts
  - src/desktop/workspace/application/usecases/composer-speech.ts
  - src/desktop/workspace/application/usecases/composer-speech.test.ts
  - src/desktop/workspace/application/usecases/sessions.ts
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/workspace/ui/chrome/chat-sign.tsx
  - src/desktop/voice/application/call-pill.ts
  - src/desktop/voice/adapters/store-chats.ts
  - src/desktop/voice/adapters/webrtc-transport.ts
  - src-tauri/src/speech/application/hearing.rs
  - src-tauri/src/speech/infrastructure/recognizer.rs
  - src-tauri/Info.plist
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Finalizing
    section: Commit to the draft, not to Send
model:
  spec: tla/services/desktop/chat/ComposerDictation.tla
  config: tla/services/desktop/chat/ComposerDictation.cfg
modelCheck:
  sourceRevision: "dada90bacc007a200619a69150b59904ff7c757a"
  checker: tlc-1.7.4
  date: 2026-12-30T03:42:14.584Z
  config: tla/services/desktop/chat/ComposerDictation.cfg
  modelDigest: 761c10f17b4adae96e39a6863d5fa58ee26fde01ffbb654b37c10e28e790a3d9
  states: 1610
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
    - ClosedBoxIsLeftAlone
    - ClosedBoxNeverListens
  broke: []
  unchecked: []
---
# Dictate into the desktop composer

Press the microphone in the composer, speak, then press **Done**. The words land in the draft at the cursor. **Cancel** leaves the draft as it was. The words are sent only through the usual Send. Talk stays a separate live voice call.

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

## Speak into a small box

The boxes that open over text or beside it have the microphone too: a comment on selected words, a quote's comment, an artifact's comments, a reply in the Agents overview, an issue's comment and answer, a comment on a GitHub issue, and the answers and reasons in Decisions. They share the one attempt of the window.

- **Only with the model already here.** A small box shows no microphone until the speech model is on this computer, so it never starts a download.
- **The box owns its words.** They go into its own text at the cursor, by the same rules as in a message. Once the text has changed in between, they go to its end, and cancelled words can no longer be brought back. The Agents reply is the exception, because its text is the chat's draft.
- **Closing is Cancel.** A box and its text go away together, so nothing is left to write into. Closing the box in any way ends the attempt, gives the microphone back and drops the words. Sending what the box holds does the same, and so does asking it about something else. This differs from a chat, whose draft stays when another chat opens. The Agents reply again follows the chat: the speaking goes on after the reply closes.
- **Escape cancels the speaking first.** Only the next Escape closes the box or the window around it. This holds for the buttons beside the box too. A menu that is open, or another text box on the page, keeps its own Escape. Return means Done, with any key held beside it, and Send waits as it does in a message. The key does nothing more until it is let go, so holding it never sends.
- **One at a time.** While words go somewhere else, the microphone of a box says where and does nothing. The microphone of a composer leads back to the box.

```mermaid card=lifecycle title="A small box while it is spoken into"
stateDiagram-v2
    [*] --> Open
    Open --> Asking: Microphone pressed [speech model here, no other attempt] / mark the cursor, ask
    Asking --> Recording: Grant
    Asking --> Open: Denied, Escape
    Recording --> Finalizing: Done or Return
    Recording --> Open: Escape / keep the words for undo
    Finalizing --> Open: Final words / insert at the mark
    Finalizing --> Open: Failed / insert the words heard so far
    Open --> [*]: Box closed
    Asking --> [*]: Box closed / a late grant is released
    Recording --> [*]: Box closed / request release, no write
    Finalizing --> [*]: Box closed / no write
```

## Release the microphone independently

The [desktop capture lease](../capture-lease.md) owns admission and exact
release for Talk and dictation, and one [adapter](../../../../../src/capture/adapters/microphone.ts) asks for the microphone for both.
The draft owner makes no microphone decision. At Done the
adapter gives the microphone back at once and hands over the part of the sound
it still holds, so the last word is not cut off. Final words are asked for
after that part, or after half a second without it. Cancel retires the result independently:
**Done → Cancel → Released → Final** frees the confirmed lease but requests
no finalization and makes no draft write. A new owner need not wait for a
former dictation's final result. If the microphone cannot be confirmed closed,
the lease tells the person so, the words heard so far are kept and no final
words are asked for.

## Who owns what

| Fact | Owner |
| --- | --- |
| Which draft is spoken into, where the words go, and what undo brings back | The workspace, in [composer speech](../../../../../src/desktop/workspace/application/usecases/composer-speech.ts) |
| Which small box is spoken into, and its undo | The [spoken boxes](../../../../../src/dictation/application/spoken-boxes.ts) of the window; the text stays with the box |
| The attempt: its phase, the words heard so far, the sound still to be heard | The [dictation controller](../../../../../src/dictation/application/dictation-controller.ts), one in a window |
| The microphone | The [capture lease](../capture-lease.md) |
| The model file, and the recognizer of one attempt | The desktop host, in [speech](../../../../../src-tauri/src/speech/mod.rs) |
| What the floating pill shows | One [follower](../../../../../src/desktop/voice/application/call-pill.ts), which draws dictation before a paused call |

The window sends the host sound in parts of at most 20 seconds, one at a time, under the attempt's token. The host answers with all settled words and the open ones that may still change. It loads the model for an attempt and frees it at the end. No answer within 20 seconds is a failure. Two minutes without a new word count as Done.

The microphone is there only in the desktop app, for the composer of a chat and of a new chat, and for the small boxes above. A browser window has none. The [floating panel](compose-and-send-the-first-message.md) has it in the [reply to selected words](../workspace/chat-quotes.md) only: its page holds no draft to speak into, just that box. The panel and the keys held to ask share one recognizer in the host, which holds one attempt for each window, so a page that reloads ends only its own. When the keys are held while the panel listens, the host tells the panel, which lets go of the microphone and finishes as on Done, so its last words land too. Closing the panel ends its speaking the same way as Done. Capability is checked without probing the microphone. There is no permission prompt or model download at first launch; both wait for the first press. No sound is uploaded or kept, and there is no spoken reply and no global shortcut.

The engine is [tinyasr](https://github.com/dkaraush/tinyasr), copied into `vendor/tinyasr`, with one pinned English model. The checks in a browser use a made-up microphone and made-up words. A real microphone, the macOS permission, accents and noise are checked by hand.

## Bounded rule model

The initial state selects one of four bounded schedules:

| Schedule | Explores | Holds fixed |
| --- | --- | --- |
| Route | Two attempts, two drafts, and an away-and-back view sequence; early, late, and repeated final or failure callbacks | No draft edits, replacement, or Talk capture |
| Draft | One attempt; edits, insertion, undo after Cancel, one Send of a captured selection, refusal, Talk's Send, or replacement | One view; Talk Send is an outside event, not a second capture |
| Mic | Two dictation requests and one competing Talk request; denial, cancellation, late grants in both directions, and duplicate releases | One view; no words are delivered |
| Box | One attempt in a small box, closed at any moment, also before it; late grants, finals and failures | No edits, navigation, Send or Talk |

| Rule | Meaning |
| --- | --- |
| `OnlyLiveStoppedFinal` | Final words count once, from the current attempt, after Done. |
| `OnlyFinalEditsDraft` | A preview never changes the draft. |
| `PreserveLiveDraft` | The insert goes to the attempt's own draft and keeps newer typing. |
| `WordsSurvive` | Opening another chat or a failure does not lose words already heard. |
| `UndoOnlyUntouched` | Undo works only while the draft is as Cancel left it. |
| `AskOnlyOnScreen` | The microphone is asked for only by the chat on screen. |
| `ClosedBoxNeverListens`, `ClosedBoxIsLeftAlone` | A closed box ends its attempt and is never written to. |
| `NoSendWhileSpeaking` | A draft is not sent while it is spoken into. |
| `NeverAutoSend` | Dictation never sends. |
| `OnlySelectedDraftIsConsumed` | Send takes exactly the selected draft; Talk takes none. |
| `DisposeLateGrant`, `OnlyMatchingRelease`, `ReleaseRemainsOwed`, `ExclusiveMic` | One owner of the microphone, released exactly once. |
| `OnlyLiveRetires`, `NoRevokedFinalization`, `ReleasedBeforeFinalization` | Old events end nothing newer, and final words are asked for only after release. |

The [controller test](../../../../../src/dictation/application/dictation-controller.test.ts) drives the real controller through random orders of the same events, and the [feature](../../../../../design/features/desktop/composer-dictation.md) names the checks in a window.

The schedules do not explore every combination. The model assumes the microphone and the engine are available, and abstracts preview drawing, spaces and capitals, attachments and timeouts. The [capture lease model](../capture-lease.md#bounded-rule-model) owns the exact release protocol. Deadlock checking is off because a request may never be answered. There is no fairness or liveness claim.

## Verification and reproduction

Use **Check rules** on this page in Nessa Docs, or run the baseline and the negative controls:

```sh
NESSA_DOCS_ROOT="$NESSA_DOCS_CHECKOUT" node scripts/state-docs/probe-models.mjs \
  --page=desktop-chat-dictate-into-the-composer
```

Each control in [composer-dictation.mjs](../../../../../scripts/state-docs/probes/composer-dictation.mjs) puts one defect into the model, such as dropping the words when another chat opens, and must break the rule named beside it.
